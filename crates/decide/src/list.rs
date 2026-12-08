//! The lists and maps a work's records and the work keep that grow with the work, which count what is read of them
//! ([`crate::entries_read`]), into the count the index kept of the records counts into: a reading that goes through a
//! whole list, however it is written, is counted as reading every entry, and one that reads a few entries is counted
//! for those. So a test can hold that what a step reads does not grow with the work's history, whatever the step
//! reads it through.
//!
//! A [`List`] gives its slice, so the code that reads it reads it as a vector, and each use of the whole slice counts
//! every entry, as does a copy of the list, a comparison, a printing, its writing out and its vector taken whole. Its
//! own methods count only the entries they give: by position, the last, those after a position, those from a place on,
//! and those from the end back, each as it is given. A [`Map`] does the same for an ordered map. The
//! index in this crate turns positions into entries through an access that does not count ([`List::at`],
//! [`List::tail_from`]), as it counts each entry it gives by hand; and a debug check, as of the index built anew against
//! the one kept, reads in a scope that counts nothing ([`crate::uncounted`]), so that a test counts what the engine's
//! own path reads.

use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::collections::btree_map;
use std::fmt;
use std::ops::{
    Deref, DerefMut, Index, IndexMut, Range, RangeBounds, RangeFrom, RangeFull, RangeInclusive, RangeTo,
    RangeToInclusive,
};

use serde::{Deserialize, Serialize, Serializer};

use crate::index::count_entries;
use crate::records::Seq;

/// Counts this many entries as read.
fn counted(entries: usize) {
    count_entries(entries as u64);
}

/// Counts this many entries of a work as read, into the count the lists and the index count into
/// ([`crate::entries_read`]): for a structure of another crate that counts what is read of it as they do.
#[doc(hidden)]
pub fn count_read(entries: usize) {
    counted(entries);
}

/// A list of entries that counts what is read of it. It may hold its entries from a position on ([`List::hold_from`]):
/// those before it are not held, and a position is counted from the list's first entry whatever is held, so that a
/// position read once stays the same. A list holds its last entry whatever it drops, so that the latest entry of a
/// list, which the next place and the next name are read from ([`crate::Records`], crate `work`), is always read. A
/// read that reaches before the first entry held is refused, a panic in every build, so that no reader takes a part of
/// a list for the whole of it; and so is a change that would leave a list that dropped entries holding none.
pub struct List<T> {
    /// How many of the list's entries come before the first one held.
    first: usize,
    /// The entries held, from the position `first` on.
    entries: Vec<T>,
}

/// Refuses a read that reaches before the first entry held, of a list that holds its entries from `first` on: a panic,
/// in every build, as what the reader would be given is not what it asked for.
#[track_caller]
fn refuse_before(first: usize, what: &str) {
    assert!(
        first == 0,
        "{what} reaches before the first entry the list holds, at position {first}"
    );
}

impl<T> List<T> {
    pub fn new() -> Self {
        List {
            first: 0,
            entries: Vec::new(),
        }
    }

    /// How many entries the list has, counted from its first whatever it holds, which reads none of them.
    pub fn len(&self) -> usize {
        self.first + self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The position of the first entry the list holds: 0 where it holds every entry.
    pub fn held_from(&self) -> usize {
        self.first
    }

    /// Drops the entries before this position, but the last entry, which the list holds whatever it drops; nothing
    /// where it holds none before the position. Reads none of them.
    pub fn hold_from(&mut self, position: usize) {
        let keep = position.min(self.len().saturating_sub(1));
        if keep > self.first {
            self.entries.drain(..keep - self.first);
            self.first = keep;
        }
    }

    /// The position among the entries held of the entry at this position of the list; none, refused, where it is
    /// before the first held.
    #[track_caller]
    fn held(&self, i: usize) -> Option<usize> {
        let k = i.checked_sub(self.first);
        if k.is_none() {
            refuse_before(self.first, "a read by position");
        }
        k
    }

    /// The entry at this position, counted as read where there is one.
    #[track_caller]
    pub fn get(&self, i: usize) -> Option<&T> {
        let entry = self.held(i).and_then(|k| self.entries.get(k));
        counted(usize::from(entry.is_some()));
        entry
    }

    #[track_caller]
    pub fn get_mut(&mut self, i: usize) -> Option<&mut T> {
        let k = self.held(i);
        let entry = k.and_then(|k| self.entries.get_mut(k));
        counted(usize::from(entry.is_some()));
        entry
    }

    #[track_caller]
    pub fn first(&self) -> Option<&T> {
        self.get(0)
    }

    /// The first entry the list holds, counted as read where there is one: its first, where it holds every entry.
    pub fn first_held(&self) -> Option<&T> {
        self.get(self.first)
    }

    pub fn last(&self) -> Option<&T> {
        let entry = self.entries.last();
        counted(usize::from(entry.is_some()));
        entry
    }

    #[track_caller]
    pub fn first_mut(&mut self) -> Option<&mut T> {
        self.get_mut(0)
    }

    pub fn last_mut(&mut self) -> Option<&mut T> {
        let entry = self.entries.last_mut();
        counted(usize::from(entry.is_some()));
        entry
    }

    /// How many entries, from the first, the predicate holds of, the list being in the order that makes it hold of a
    /// first part of it and of none after: a position, which gives no entry, and so counts none. Refused where the
    /// predicate holds of no entry held while the list holds none before them, as the position may then be before them.
    #[track_caller]
    pub fn partition_point(&self, holds: impl FnMut(&T) -> bool) -> usize {
        let k = self.entries.partition_point(holds);
        if k == 0 {
            refuse_before(self.first, "a search by halving");
        }
        self.first + k
    }

    /// The position, among the entries held, before the first the predicate does not hold of, the list being in the
    /// order that makes it hold of a first part of it: never before the first entry held, which a list held from a
    /// position is held from again by ([`List::hold_from`]). Gives no entry, and so counts none.
    pub fn partition_point_held(&self, holds: impl FnMut(&T) -> bool) -> usize {
        self.first + self.entries.partition_point(holds)
    }

    /// The entries after the first `n`, each counted as read; none where it holds no more.
    #[track_caller]
    pub fn after(&self, n: usize) -> &[T] {
        // default: a position before the first held is refused, and the entries held are those after it.
        let k = self.held(n).unwrap_or(0);
        // default: a list of no more than `n` entries has none after them.
        let after = self.entries.get(k..).unwrap_or(&[]);
        counted(after.len());
        after
    }

    /// The entries from the place `from` on, each entry's place as `at` gives it, the list being in the order of their
    /// places: found by halving the list, and each entry given counted as read.
    #[track_caller]
    pub fn since(&self, from: Seq, at: impl Fn(&T) -> Seq) -> &[T] {
        let k = self.entries.partition_point(|entry| at(entry) < from);
        if k == 0 {
            refuse_before(self.first, "a read from a place");
        }
        let since = &self.entries[k..];
        counted(since.len());
        since
    }

    /// The entries from the last back, each counted as read as it is given; one read past the first held is refused.
    pub fn back(&self) -> impl Iterator<Item = &T> + '_ {
        let first = self.first;
        (self.entries.iter().rev().inspect(|_| counted(1))).chain(std::iter::from_fn(move || {
            refuse_before(first, "a read from the end back");
            None
        }))
    }

    /// Reads from the last entry back to the first the predicate holds of: that entry, where there is one, and the
    /// entries after it, every entry read counted once. Refused where none held is one and the list holds none before.
    #[track_caller]
    pub fn back_to(&self, holds: impl FnMut(&T) -> bool) -> (Option<&T>, &[T]) {
        let found = self.entries.iter().rposition(holds);
        if found.is_none() {
            refuse_before(self.first, "a read from the end back");
        }
        // default: where the predicate holds of no entry, every entry was read, and every entry comes after none.
        let (read, from) = found.map_or((self.entries.len(), 0), |i| (self.entries.len() - i, i + 1));
        counted(read);
        (found.map(|i| &self.entries[i]), &self.entries[from..])
    }

    /// The entry at this position, which the index of the records turns a position it holds into, counting it itself.
    /// It reads as indexing does, and counts nothing.
    pub(crate) fn at(&self, i: usize) -> &T {
        &self.entries[i
            .checked_sub(self.first)
            .expect("the index reads only entries the list holds")]
    }

    /// The entries after the first `n`, which the index of the records reads as it is brought up, counting them itself.
    /// It counts nothing.
    #[track_caller]
    pub(crate) fn tail_from(&self, n: usize) -> &[T] {
        // default: a position before the first held is refused, and the entries held are those after it.
        let k = self.held(n).unwrap_or(0);
        // default: a list of no more than `n` entries has none after them.
        self.entries.get(k..).unwrap_or(&[])
    }

    /// The whole list as a slice, every entry counted as read.
    #[track_caller]
    pub fn as_slice(&self) -> &[T] {
        self
    }

    pub fn push(&mut self, entry: T) {
        self.entries.push(entry);
    }

    /// Takes the last entry out; refused where it is the only one held of a list that dropped entries.
    #[track_caller]
    pub fn pop(&mut self) -> Option<T> {
        self.keeps_one(self.entries.len().saturating_sub(1));
        self.entries.pop()
    }

    /// Refuses a change that would leave this many entries held of a list that dropped entries, where that is none.
    #[track_caller]
    fn keeps_one(&self, held: usize) {
        assert!(
            held > 0 || self.first == 0,
            "a change would leave none held of a list held from position {}",
            self.first
        );
    }

    #[track_caller]
    pub fn insert(&mut self, i: usize, entry: T) {
        // default: a position before the first held is refused, and the entry goes first of those held.
        let k = self.held(i).unwrap_or(0);
        self.entries.insert(k, entry);
    }

    #[track_caller]
    pub fn remove(&mut self, i: usize) -> T {
        let k = self.held(i).expect("an entry removed is one the list holds");
        self.keeps_one(self.entries.len().saturating_sub(1));
        self.entries.remove(k)
    }

    /// Keeps the entries the predicate holds of, every entry counted as read.
    #[track_caller]
    pub fn retain(&mut self, keep: impl FnMut(&T) -> bool) {
        refuse_before(self.first, "a change of every entry");
        counted(self.entries.len());
        self.entries.retain(keep);
    }

    #[track_caller]
    pub fn truncate(&mut self, len: usize) {
        // default: a length before the first held is refused, and every entry held goes.
        let k = self.held(len).unwrap_or(0);
        self.keeps_one(k.min(self.entries.len()));
        self.entries.truncate(k);
    }

    /// Takes every entry out: the list holds none, and has none before.
    pub fn clear(&mut self) {
        self.first = 0;
        self.entries.clear();
    }

    #[track_caller]
    pub fn append(&mut self, other: &mut List<T>) {
        refuse_before(other.first, "a list appended");
        self.entries.append(&mut other.entries);
    }

    /// Takes out the entries in the range, each counted as read.
    #[track_caller]
    pub fn drain<R: RangeBounds<usize>>(&mut self, range: R) -> std::vec::Drain<'_, T> {
        let held = self.held_range(range);
        self.keeps_one(self.entries.len() - held.len().min(self.entries.len()));
        let drain = self.entries.drain(held);
        counted(drain.len());
        drain
    }

    /// The entries from position `at` on, taken out, each counted as read.
    #[track_caller]
    pub fn split_off(&mut self, at: usize) -> List<T> {
        // default: a position before the first held is refused, and every entry held is taken.
        let k = self.held(at).unwrap_or(0);
        self.keeps_one(k.min(self.entries.len()));
        let after = self.entries.split_off(k);
        counted(after.len());
        List::from(after)
    }

    /// The entries as a vector, every entry counted as read: what reads the vector reads them uncounted.
    #[track_caller]
    pub fn into_vec(self) -> Vec<T> {
        refuse_before(self.first, "the list taken whole");
        counted(self.entries.len());
        self.entries
    }

    /// The positions among the entries held of the range of positions of the list; a range that reaches before the
    /// first held is refused.
    #[track_caller]
    fn held_range(&self, range: impl RangeBounds<usize>) -> Range<usize> {
        use std::ops::Bound;
        let start = match range.start_bound() {
            Bound::Included(&s) => s,
            Bound::Excluded(&s) => s + 1,
            Bound::Unbounded => 0,
        };
        let end = match range.end_bound() {
            Bound::Included(&e) => e + 1,
            Bound::Excluded(&e) => e,
            Bound::Unbounded => self.len(),
        };
        // default: a start before the first held is refused, and the range is read from the first held.
        let start = self.held(start).unwrap_or(0);
        start..end.saturating_sub(self.first).max(start)
    }
}

impl<T> Default for List<T> {
    fn default() -> Self {
        List::new()
    }
}

/// Every entry of the slice is counted as read; refused where the list holds its entries from a position on.
impl<T> Deref for List<T> {
    type Target = [T];

    #[track_caller]
    fn deref(&self) -> &[T] {
        refuse_before(self.first, "the list read whole");
        counted(self.entries.len());
        &self.entries
    }
}

/// Every entry of the slice is counted as read; refused where the list holds its entries from a position on.
impl<T> DerefMut for List<T> {
    #[track_caller]
    fn deref_mut(&mut self) -> &mut [T] {
        refuse_before(self.first, "the list read whole");
        counted(self.entries.len());
        &mut self.entries
    }
}

impl<T> Index<usize> for List<T> {
    type Output = T;

    #[track_caller]
    fn index(&self, i: usize) -> &T {
        counted(1);
        &self.entries[self
            .held(i)
            .expect("an entry read by its position is one the list holds")]
    }
}

impl<T> IndexMut<usize> for List<T> {
    #[track_caller]
    fn index_mut(&mut self, i: usize) -> &mut T {
        counted(1);
        let k = self
            .held(i)
            .expect("an entry read by its position is one the list holds");
        &mut self.entries[k]
    }
}

/// A range of a list, each of its entries counted as read: a range that reaches before the first entry held is refused.
macro_rules! index_range {
    ($($range:ty),*) => {$(
        impl<T> Index<$range> for List<T> {
            type Output = [T];

            #[track_caller]
            fn index(&self, range: $range) -> &[T] {
                let part = &self.entries[self.held_range(range)];
                counted(part.len());
                part
            }
        }

        impl<T> IndexMut<$range> for List<T> {
            #[track_caller]
            fn index_mut(&mut self, range: $range) -> &mut [T] {
                let held = self.held_range(range);
                let part = &mut self.entries[held];
                counted(part.len());
                part
            }
        }
    )*};
}

index_range!(
    Range<usize>,
    RangeFrom<usize>,
    RangeTo<usize>,
    RangeFull,
    RangeInclusive<usize>,
    RangeToInclusive<usize>
);

/// A copy reads every entry held, each counted as read, and holds them from the same position.
impl<T: Clone> Clone for List<T> {
    fn clone(&self) -> Self {
        counted(self.entries.len());
        List {
            first: self.first,
            entries: self.entries.clone(),
        }
    }
}

/// A comparison reads every entry held of both lists, each counted as read: two lists are alike where they hold the
/// same entries from the same position.
impl<T: PartialEq> PartialEq for List<T> {
    fn eq(&self, other: &Self) -> bool {
        counted(self.entries.len() + other.entries.len());
        self.first == other.first && self.entries == other.entries
    }
}

impl<T: Eq> Eq for List<T> {}

/// Every entry held is counted as read: printed as the vector of them, after the position they are held from where it
/// is not the first.
impl<T: fmt::Debug> fmt::Debug for List<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        counted(self.entries.len());
        if self.first > 0 {
            write!(f, "from {}: ", self.first)?;
        }
        self.entries.fmt(f)
    }
}

/// Written as the vector it holds, every entry counted as read; refused where the list holds its entries from a
/// position on, as what is written would read as the whole list.
impl<T: Serialize> Serialize for List<T> {
    #[track_caller]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        refuse_before(self.first, "the list written whole");
        counted(self.entries.len());
        self.entries.serialize(serializer)
    }
}

/// Read as the vector of every entry, held from the first.
impl<'de, T: Deserialize<'de>> Deserialize<'de> for List<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::deserialize(deserializer).map(List::from)
    }
}

impl<T> From<Vec<T>> for List<T> {
    fn from(entries: Vec<T>) -> Self {
        List { first: 0, entries }
    }
}

impl<T, const N: usize> From<[T; N]> for List<T> {
    fn from(entries: [T; N]) -> Self {
        List::from(Vec::from(entries))
    }
}

impl<T> FromIterator<T> for List<T> {
    fn from_iter<I: IntoIterator<Item = T>>(entries: I) -> Self {
        List::from(entries.into_iter().collect::<Vec<T>>())
    }
}

impl<T> Extend<T> for List<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, entries: I) {
        self.entries.extend(entries);
    }
}

impl<'a, T: Copy + 'a> Extend<&'a T> for List<T> {
    fn extend<I: IntoIterator<Item = &'a T>>(&mut self, entries: I) {
        self.entries.extend(entries);
    }
}

/// Every entry is counted as read; refused where the list holds its entries from a position on.
impl<T> IntoIterator for List<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    #[track_caller]
    fn into_iter(self) -> Self::IntoIter {
        refuse_before(self.first, "the list taken whole");
        counted(self.entries.len());
        self.entries.into_iter()
    }
}

/// Every entry is counted as read.
impl<'a, T> IntoIterator for &'a List<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    #[track_caller]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Every entry is counted as read.
impl<'a, T> IntoIterator for &'a mut List<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    #[track_caller]
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<T: PartialEq<U>, U> PartialEq<Vec<U>> for List<T> {
    #[track_caller]
    fn eq(&self, other: &Vec<U>) -> bool {
        refuse_before(self.first, "the list compared whole");
        counted(self.entries.len());
        self.entries == *other
    }
}

impl<T: PartialEq<U>, U> PartialEq<[U]> for List<T> {
    #[track_caller]
    fn eq(&self, other: &[U]) -> bool {
        refuse_before(self.first, "the list compared whole");
        counted(self.entries.len());
        self.entries == other
    }
}

impl<T: PartialEq<U>, U> PartialEq<&[U]> for List<T> {
    #[track_caller]
    fn eq(&self, other: &&[U]) -> bool {
        refuse_before(self.first, "the list compared whole");
        counted(self.entries.len());
        self.entries == *other
    }
}

impl<T: PartialEq<U>, U, const N: usize> PartialEq<[U; N]> for List<T> {
    #[track_caller]
    fn eq(&self, other: &[U; N]) -> bool {
        refuse_before(self.first, "the list compared whole");
        counted(self.entries.len());
        self.entries == *other
    }
}

/// An ordered map that counts what is read of it, as a [`List`] does: its whole map, and each whole iteration, counts
/// every entry; its own methods count the entries they give. It may hold its entries from a key on ([`Map::hold_from`]),
/// those of a lower key not held, and a read or a write that reaches below that key is refused as a [`List`]'s that
/// reaches before what it holds is: a panic in every build.
pub struct Map<K: Ord, V> {
    /// The lowest key held, where the map holds its entries from a key on; none where it holds every entry.
    from: Option<K>,
    /// How many entries of a lower key were dropped: what the map's count counts beside those held.
    dropped: usize,
    entries: BTreeMap<K, V>,
}

/// Refuses a read or a write of a map that reaches below the lowest key it holds: a panic, in every build, as what the
/// reader would be given is not what it asked for.
#[track_caller]
fn refuse_below(below: bool, what: &str) {
    assert!(!below, "{what} reaches below the lowest key the map holds");
}

impl<K: Ord, V> Map<K, V> {
    pub fn new() -> Self {
        Map {
            from: None,
            dropped: 0,
            entries: BTreeMap::new(),
        }
    }

    /// Whether this key is below the lowest the map holds.
    fn below<Q: Ord + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.from.as_ref().is_some_and(|from| key < from.borrow())
    }

    /// Refuses a reading of the map that reaches below its lowest key held: of every entry, or from its first.
    #[track_caller]
    fn refuse_whole(&self, what: &str) {
        refuse_below(self.from.is_some(), what);
    }

    /// Drops the entries of a key below this one, and refuses a reading or a change below it from then on; nothing where
    /// the map is held from this key or a higher one already. Reads none of the entries.
    pub fn hold_from(&mut self, key: K) {
        if self.from.as_ref().is_some_and(|from| key <= *from) {
            return;
        }
        let kept = self.entries.split_off(&key);
        self.dropped += self.entries.len();
        self.entries = kept;
        self.from = Some(key);
    }

    /// The lowest key the map holds its entries from, where it holds them from one.
    pub fn held_from(&self) -> Option<&K> {
        self.from.as_ref()
    }

    /// How many entries it has, those dropped with those held, which reads none of them.
    pub fn len(&self) -> usize {
        self.dropped + self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The value of the key, counted as read where it holds one.
    #[track_caller]
    pub fn get<Q: Ord + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        refuse_below(self.below(key), "a read by key");
        let value = self.entries.get(key);
        counted(usize::from(value.is_some()));
        value
    }

    #[track_caller]
    pub fn get_mut<Q: Ord + ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        refuse_below(self.below(key), "a read by key");
        let value = self.entries.get_mut(key);
        counted(usize::from(value.is_some()));
        value
    }

    #[track_caller]
    pub fn get_key_value<Q: Ord + ?Sized>(&self, key: &Q) -> Option<(&K, &V)>
    where
        K: Borrow<Q>,
    {
        refuse_below(self.below(key), "a read by key");
        let entry = self.entries.get_key_value(key);
        counted(usize::from(entry.is_some()));
        entry
    }

    /// Whether it holds the key, which reads one entry where it does.
    #[track_caller]
    pub fn contains_key<Q: Ord + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.get(key).is_some()
    }

    #[track_caller]
    pub fn first_key_value(&self) -> Option<(&K, &V)> {
        self.refuse_whole("a read of the first entry");
        let entry = self.entries.first_key_value();
        counted(usize::from(entry.is_some()));
        entry
    }

    /// The entry of the highest key, counted as read; refused where the map holds none and dropped some.
    #[track_caller]
    pub fn last_key_value(&self) -> Option<(&K, &V)> {
        refuse_below(self.entries.is_empty() && self.dropped > 0, "a read of the last entry");
        let entry = self.entries.last_key_value();
        counted(usize::from(entry.is_some()));
        entry
    }

    /// The entries in the range of keys, each counted as read as it is given; a range that reaches below the lowest key
    /// held is refused.
    #[track_caller]
    pub fn range<Q: Ord + ?Sized, R: RangeBounds<Q>>(&self, range: R) -> impl DoubleEndedIterator<Item = (&K, &V)>
    where
        K: Borrow<Q>,
    {
        let below = match range.start_bound() {
            std::ops::Bound::Included(start) | std::ops::Bound::Excluded(start) => self.below(start),
            std::ops::Bound::Unbounded => self.from.is_some(),
        };
        refuse_below(below, "a read of a range");
        self.entries.range(range).inspect(|_| counted(1))
    }

    /// The entry of the key, to be put in or changed, which reads one entry.
    #[track_caller]
    pub fn entry(&mut self, key: K) -> btree_map::Entry<'_, K, V> {
        refuse_below(self.below(&key), "a write by key");
        counted(1);
        self.entries.entry(key)
    }

    /// Puts the value under the key: the one it held, where it held one.
    #[track_caller]
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        refuse_below(self.below(&key), "a write by key");
        self.entries.insert(key, value)
    }

    #[track_caller]
    pub fn remove<Q: Ord + ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
    {
        refuse_below(self.below(key), "a write by key");
        self.entries.remove(key)
    }

    /// Keeps the entries the predicate holds of, every entry counted as read.
    #[track_caller]
    pub fn retain(&mut self, keep: impl FnMut(&K, &mut V) -> bool) {
        self.refuse_whole("a change of every entry");
        counted(self.entries.len());
        self.entries.retain(keep);
    }

    /// Takes every entry out: the map holds none, and dropped none.
    pub fn clear(&mut self) {
        self.from = None;
        self.dropped = 0;
        self.entries.clear();
    }

    /// The entries as an ordered map, every entry counted as read: what reads the map reads them uncounted.
    #[track_caller]
    pub fn into_map(self) -> BTreeMap<K, V> {
        self.refuse_whole("the map taken whole");
        counted(self.entries.len());
        self.entries
    }
}

impl<K: Ord, V> Default for Map<K, V> {
    fn default() -> Self {
        Map::new()
    }
}

/// Every entry of the map is counted as read; refused where the map holds its entries from a key on.
impl<K: Ord, V> Deref for Map<K, V> {
    type Target = BTreeMap<K, V>;

    #[track_caller]
    fn deref(&self) -> &BTreeMap<K, V> {
        self.refuse_whole("the map read whole");
        counted(self.entries.len());
        &self.entries
    }
}

/// Every entry of the map is counted as read; refused where the map holds its entries from a key on.
impl<K: Ord, V> DerefMut for Map<K, V> {
    #[track_caller]
    fn deref_mut(&mut self) -> &mut BTreeMap<K, V> {
        self.refuse_whole("the map read whole");
        counted(self.entries.len());
        &mut self.entries
    }
}

impl<K: Ord + Borrow<Q>, Q: Ord + ?Sized, V> Index<&Q> for Map<K, V> {
    type Output = V;

    #[track_caller]
    fn index(&self, key: &Q) -> &V {
        refuse_below(self.below(key), "a read by key");
        counted(1);
        &self.entries[key]
    }
}

/// A copy reads every entry held, each counted as read, and holds them from the same key.
impl<K: Ord + Clone, V: Clone> Clone for Map<K, V> {
    fn clone(&self) -> Self {
        counted(self.entries.len());
        Map {
            from: self.from.clone(),
            dropped: self.dropped,
            entries: self.entries.clone(),
        }
    }
}

/// A comparison reads every entry held of both maps, each counted as read: two maps are alike where they hold the same
/// entries from the same key, having dropped as many.
impl<K: Ord, V: PartialEq> PartialEq for Map<K, V> {
    fn eq(&self, other: &Self) -> bool {
        counted(self.entries.len() + other.entries.len());
        self.from == other.from && self.dropped == other.dropped && self.entries == other.entries
    }
}

impl<K: Ord, V: Eq> Eq for Map<K, V> {}

/// Every entry held is counted as read: printed as the ordered map of them, after the key they are held from where they
/// are held from one.
impl<K: Ord + fmt::Debug, V: fmt::Debug> fmt::Debug for Map<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        counted(self.entries.len());
        if let Some(from) = &self.from {
            write!(f, "from {from:?}: ")?;
        }
        self.entries.fmt(f)
    }
}

/// Written as the ordered map it holds, every entry counted as read; refused where the map holds its entries from a key
/// on, as what is written would read as the whole map.
impl<K: Ord + Serialize, V: Serialize> Serialize for Map<K, V> {
    #[track_caller]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.refuse_whole("the map written whole");
        counted(self.entries.len());
        self.entries.serialize(serializer)
    }
}

/// Read as the ordered map of every entry, held whole.
impl<'de, K: Ord + Deserialize<'de>, V: Deserialize<'de>> Deserialize<'de> for Map<K, V> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        BTreeMap::deserialize(deserializer).map(Map::from)
    }
}

impl<K: Ord, V> From<BTreeMap<K, V>> for Map<K, V> {
    fn from(entries: BTreeMap<K, V>) -> Self {
        Map {
            from: None,
            dropped: 0,
            entries,
        }
    }
}

impl<K: Ord, V, const N: usize> From<[(K, V); N]> for Map<K, V> {
    fn from(entries: [(K, V); N]) -> Self {
        Map::from(BTreeMap::from(entries))
    }
}

impl<K: Ord, V> FromIterator<(K, V)> for Map<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Self {
        Map::from(entries.into_iter().collect::<BTreeMap<K, V>>())
    }
}

impl<K: Ord, V> Extend<(K, V)> for Map<K, V> {
    #[track_caller]
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, entries: I) {
        for (key, value) in entries {
            self.insert(key, value);
        }
    }
}

/// Every entry is counted as read; refused where the map holds its entries from a key on.
impl<K: Ord, V> IntoIterator for Map<K, V> {
    type Item = (K, V);
    type IntoIter = btree_map::IntoIter<K, V>;

    #[track_caller]
    fn into_iter(self) -> Self::IntoIter {
        self.refuse_whole("the map taken whole");
        counted(self.entries.len());
        self.entries.into_iter()
    }
}

/// Every entry is counted as read.
impl<'a, K: Ord, V> IntoIterator for &'a Map<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = btree_map::Iter<'a, K, V>;

    #[track_caller]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Every entry is counted as read.
impl<'a, K: Ord, V> IntoIterator for &'a mut Map<K, V> {
    type Item = (&'a K, &'a mut V);
    type IntoIter = btree_map::IterMut<'a, K, V>;

    #[track_caller]
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<K: Ord, V: PartialEq> PartialEq<BTreeMap<K, V>> for Map<K, V> {
    #[track_caller]
    fn eq(&self, other: &BTreeMap<K, V>) -> bool {
        self.refuse_whole("the map compared whole");
        counted(self.entries.len());
        self.entries == *other
    }
}
