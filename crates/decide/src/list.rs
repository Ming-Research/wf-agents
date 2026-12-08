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
/// every entry; its own methods count the entries they give.
#[derive(Deserialize)]
#[serde(transparent)]
pub struct Map<K: Ord, V>(BTreeMap<K, V>);

impl<K: Ord, V> Map<K, V> {
    pub fn new() -> Self {
        Map(BTreeMap::new())
    }

    /// How many entries it holds, which reads none of them.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The value of the key, counted as read where it holds one.
    pub fn get<Q: Ord + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        let value = self.0.get(key);
        counted(usize::from(value.is_some()));
        value
    }

    pub fn get_mut<Q: Ord + ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        let value = self.0.get_mut(key);
        counted(usize::from(value.is_some()));
        value
    }

    pub fn get_key_value<Q: Ord + ?Sized>(&self, key: &Q) -> Option<(&K, &V)>
    where
        K: Borrow<Q>,
    {
        let entry = self.0.get_key_value(key);
        counted(usize::from(entry.is_some()));
        entry
    }

    /// Whether it holds the key, which reads one entry where it does.
    pub fn contains_key<Q: Ord + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.get(key).is_some()
    }

    pub fn first_key_value(&self) -> Option<(&K, &V)> {
        let entry = self.0.first_key_value();
        counted(usize::from(entry.is_some()));
        entry
    }

    pub fn last_key_value(&self) -> Option<(&K, &V)> {
        let entry = self.0.last_key_value();
        counted(usize::from(entry.is_some()));
        entry
    }

    /// The entries in the range of keys, each counted as read as it is given.
    pub fn range<Q: Ord + ?Sized, R: RangeBounds<Q>>(&self, range: R) -> impl DoubleEndedIterator<Item = (&K, &V)>
    where
        K: Borrow<Q>,
    {
        self.0.range(range).inspect(|_| counted(1))
    }

    /// The entry of the key, to be put in or changed, which reads one entry.
    pub fn entry(&mut self, key: K) -> btree_map::Entry<'_, K, V> {
        counted(1);
        self.0.entry(key)
    }

    /// Puts the value under the key: the one it held, where it held one.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.0.insert(key, value)
    }

    pub fn remove<Q: Ord + ?Sized>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
    {
        self.0.remove(key)
    }

    /// Keeps the entries the predicate holds of, every entry counted as read.
    pub fn retain(&mut self, keep: impl FnMut(&K, &mut V) -> bool) {
        counted(self.0.len());
        self.0.retain(keep);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The entries as an ordered map, every entry counted as read: what reads the map reads them uncounted.
    pub fn into_map(self) -> BTreeMap<K, V> {
        counted(self.0.len());
        self.0
    }
}

impl<K: Ord, V> Default for Map<K, V> {
    fn default() -> Self {
        Map::new()
    }
}

/// Every entry of the map is counted as read.
impl<K: Ord, V> Deref for Map<K, V> {
    type Target = BTreeMap<K, V>;

    fn deref(&self) -> &BTreeMap<K, V> {
        counted(self.0.len());
        &self.0
    }
}

/// Every entry of the map is counted as read.
impl<K: Ord, V> DerefMut for Map<K, V> {
    fn deref_mut(&mut self) -> &mut BTreeMap<K, V> {
        counted(self.0.len());
        &mut self.0
    }
}

impl<K: Ord + Borrow<Q>, Q: Ord + ?Sized, V> Index<&Q> for Map<K, V> {
    type Output = V;

    fn index(&self, key: &Q) -> &V {
        counted(1);
        &self.0[key]
    }
}

/// A copy reads every entry, each counted as read.
impl<K: Ord + Clone, V: Clone> Clone for Map<K, V> {
    fn clone(&self) -> Self {
        counted(self.0.len());
        Map(self.0.clone())
    }
}

/// A comparison reads every entry of both maps, each counted as read.
impl<K: Ord, V: PartialEq> PartialEq for Map<K, V> {
    fn eq(&self, other: &Self) -> bool {
        counted(self.0.len() + other.0.len());
        self.0 == other.0
    }
}

impl<K: Ord, V: Eq> Eq for Map<K, V> {}

/// Every entry is counted as read.
impl<K: Ord + fmt::Debug, V: fmt::Debug> fmt::Debug for Map<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        counted(self.0.len());
        self.0.fmt(f)
    }
}

/// Written as the ordered map it holds, every entry counted as read.
impl<K: Ord + Serialize, V: Serialize> Serialize for Map<K, V> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        counted(self.0.len());
        self.0.serialize(serializer)
    }
}

impl<K: Ord, V> From<BTreeMap<K, V>> for Map<K, V> {
    fn from(map: BTreeMap<K, V>) -> Self {
        Map(map)
    }
}

impl<K: Ord, V, const N: usize> From<[(K, V); N]> for Map<K, V> {
    fn from(entries: [(K, V); N]) -> Self {
        Map(entries.into())
    }
}

impl<K: Ord, V> FromIterator<(K, V)> for Map<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Self {
        Map(entries.into_iter().collect())
    }
}

impl<K: Ord, V> Extend<(K, V)> for Map<K, V> {
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, entries: I) {
        self.0.extend(entries);
    }
}

/// Every entry is counted as read.
impl<K: Ord, V> IntoIterator for Map<K, V> {
    type Item = (K, V);
    type IntoIter = btree_map::IntoIter<K, V>;

    fn into_iter(self) -> Self::IntoIter {
        counted(self.0.len());
        self.0.into_iter()
    }
}

/// Every entry is counted as read.
impl<'a, K: Ord, V> IntoIterator for &'a Map<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = btree_map::Iter<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Every entry is counted as read.
impl<'a, K: Ord, V> IntoIterator for &'a mut Map<K, V> {
    type Item = (&'a K, &'a mut V);
    type IntoIter = btree_map::IterMut<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<K: Ord, V: PartialEq> PartialEq<BTreeMap<K, V>> for Map<K, V> {
    fn eq(&self, other: &BTreeMap<K, V>) -> bool {
        counted(self.0.len());
        self.0 == *other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
