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

/// A list of entries that counts what is read of it.
#[derive(Deserialize)]
#[serde(transparent)]
pub struct List<T>(Vec<T>);

impl<T> List<T> {
    pub fn new() -> Self {
        List(Vec::new())
    }

    /// How many entries it holds, which reads none of them.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The entry at this position, counted as read where there is one.
    pub fn get(&self, i: usize) -> Option<&T> {
        let entry = self.0.get(i);
        counted(usize::from(entry.is_some()));
        entry
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut T> {
        let entry = self.0.get_mut(i);
        counted(usize::from(entry.is_some()));
        entry
    }

    pub fn first(&self) -> Option<&T> {
        self.get(0)
    }

    pub fn last(&self) -> Option<&T> {
        let entry = self.0.last();
        counted(usize::from(entry.is_some()));
        entry
    }

    pub fn first_mut(&mut self) -> Option<&mut T> {
        self.get_mut(0)
    }

    pub fn last_mut(&mut self) -> Option<&mut T> {
        let entry = self.0.last_mut();
        counted(usize::from(entry.is_some()));
        entry
    }

    /// How many entries, from the first, the predicate holds of, the list being in the order that makes it hold of a
    /// first part of it and of none after: a position, which gives no entry, and so counts none.
    pub fn partition_point(&self, holds: impl FnMut(&T) -> bool) -> usize {
        self.0.partition_point(holds)
    }

    /// The entries after the first `n`, each counted as read; none where it holds no more.
    pub fn after(&self, n: usize) -> &[T] {
        // default: a list of no more than `n` entries has none after them.
        let after = self.0.get(n..).unwrap_or(&[]);
        counted(after.len());
        after
    }

    /// The entries from the place `from` on, each entry's place as `at` gives it, the list being in the order of their
    /// places: found by halving the list, and each entry given counted as read.
    pub fn since(&self, from: Seq, at: impl Fn(&T) -> Seq) -> &[T] {
        let first = self.0.partition_point(|entry| at(entry) < from);
        self.after(first)
    }

    /// The entries from the last back, each counted as read as it is given.
    pub fn back(&self) -> impl Iterator<Item = &T> + '_ {
        self.0.iter().rev().inspect(|_| counted(1))
    }

    /// Reads from the last entry back to the first the predicate holds of: that entry, where there is one, and the
    /// entries after it, every entry read counted once.
    pub fn back_to(&self, mut holds: impl FnMut(&T) -> bool) -> (Option<&T>, &[T]) {
        let found = self.0.iter().rposition(|entry| holds(entry));
        // default: where the predicate holds of no entry, every entry was read, and every entry comes after none.
        let (read, from) = found.map_or((self.0.len(), 0), |i| (self.0.len() - i, i + 1));
        counted(read);
        (found.map(|i| &self.0[i]), &self.0[from..])
    }

    /// The entry at this position, which the index of the records turns a position it holds into, counting it itself.
    /// It reads as indexing does, and counts nothing.
    pub(crate) fn at(&self, i: usize) -> &T {
        &self.0[i]
    }

    /// The entries after the first `n`, which the index of the records reads as it is brought up, counting them itself.
    /// It counts nothing.
    pub(crate) fn tail_from(&self, n: usize) -> &[T] {
        // default: a list of no more than `n` entries has none after them.
        self.0.get(n..).unwrap_or(&[])
    }

    /// The whole list as a slice, every entry counted as read.
    pub fn as_slice(&self) -> &[T] {
        self
    }

    pub fn push(&mut self, entry: T) {
        self.0.push(entry);
    }

    pub fn pop(&mut self) -> Option<T> {
        self.0.pop()
    }

    pub fn insert(&mut self, i: usize, entry: T) {
        self.0.insert(i, entry);
    }

    pub fn remove(&mut self, i: usize) -> T {
        self.0.remove(i)
    }

    /// Keeps the entries the predicate holds of, every entry counted as read.
    pub fn retain(&mut self, keep: impl FnMut(&T) -> bool) {
        counted(self.0.len());
        self.0.retain(keep);
    }

    pub fn truncate(&mut self, len: usize) {
        self.0.truncate(len);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn append(&mut self, other: &mut List<T>) {
        self.0.append(&mut other.0);
    }

    /// Takes out the entries in the range, each counted as read.
    pub fn drain<R: RangeBounds<usize>>(&mut self, range: R) -> std::vec::Drain<'_, T> {
        let drain = self.0.drain(range);
        counted(drain.len());
        drain
    }

    /// The entries from position `at` on, taken out, each counted as read.
    pub fn split_off(&mut self, at: usize) -> List<T> {
        let after = self.0.split_off(at);
        counted(after.len());
        List(after)
    }

    /// The entries as a vector, every entry counted as read: what reads the vector reads them uncounted.
    pub fn into_vec(self) -> Vec<T> {
        counted(self.0.len());
        self.0
    }
}

impl<T> Default for List<T> {
    fn default() -> Self {
        List::new()
    }
}

/// Every entry of the slice is counted as read.
impl<T> Deref for List<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        counted(self.0.len());
        &self.0
    }
}

/// Every entry of the slice is counted as read.
impl<T> DerefMut for List<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        counted(self.0.len());
        &mut self.0
    }
}

impl<T> Index<usize> for List<T> {
    type Output = T;

    fn index(&self, i: usize) -> &T {
        counted(1);
        &self.0[i]
    }
}

impl<T> IndexMut<usize> for List<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        counted(1);
        &mut self.0[i]
    }
}

/// A range of a list, each of its entries counted as read.
macro_rules! index_range {
    ($($range:ty),*) => {$(
        impl<T> Index<$range> for List<T> {
            type Output = [T];

            fn index(&self, range: $range) -> &[T] {
                let part = &self.0[range];
                counted(part.len());
                part
            }
        }

        impl<T> IndexMut<$range> for List<T> {
            fn index_mut(&mut self, range: $range) -> &mut [T] {
                let part = &mut self.0[range];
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

/// A copy reads every entry, each counted as read.
impl<T: Clone> Clone for List<T> {
    fn clone(&self) -> Self {
        counted(self.0.len());
        List(self.0.clone())
    }
}

/// A comparison reads every entry of both lists, each counted as read.
impl<T: PartialEq> PartialEq for List<T> {
    fn eq(&self, other: &Self) -> bool {
        counted(self.0.len() + other.0.len());
        self.0 == other.0
    }
}

impl<T: Eq> Eq for List<T> {}

/// Every entry is counted as read.
impl<T: fmt::Debug> fmt::Debug for List<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        counted(self.0.len());
        self.0.fmt(f)
    }
}

/// Written as the vector it holds, every entry counted as read.
impl<T: Serialize> Serialize for List<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        counted(self.0.len());
        self.0.serialize(serializer)
    }
}

impl<T> From<Vec<T>> for List<T> {
    fn from(entries: Vec<T>) -> Self {
        List(entries)
    }
}

impl<T, const N: usize> From<[T; N]> for List<T> {
    fn from(entries: [T; N]) -> Self {
        List(entries.into())
    }
}

impl<T> FromIterator<T> for List<T> {
    fn from_iter<I: IntoIterator<Item = T>>(entries: I) -> Self {
        List(entries.into_iter().collect())
    }
}

impl<T> Extend<T> for List<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, entries: I) {
        self.0.extend(entries);
    }
}

impl<'a, T: Copy + 'a> Extend<&'a T> for List<T> {
    fn extend<I: IntoIterator<Item = &'a T>>(&mut self, entries: I) {
        self.0.extend(entries);
    }
}

/// Every entry is counted as read.
impl<T> IntoIterator for List<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        counted(self.0.len());
        self.0.into_iter()
    }
}

/// Every entry is counted as read.
impl<'a, T> IntoIterator for &'a List<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Every entry is counted as read.
impl<'a, T> IntoIterator for &'a mut List<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<T: PartialEq<U>, U> PartialEq<Vec<U>> for List<T> {
    fn eq(&self, other: &Vec<U>) -> bool {
        counted(self.0.len());
        self.0 == *other
    }
}

impl<T: PartialEq<U>, U> PartialEq<[U]> for List<T> {
    fn eq(&self, other: &[U]) -> bool {
        counted(self.0.len());
        self.0 == other
    }
}

impl<T: PartialEq<U>, U> PartialEq<&[U]> for List<T> {
    fn eq(&self, other: &&[U]) -> bool {
        counted(self.0.len());
        self.0 == *other
    }
}

impl<T: PartialEq<U>, U, const N: usize> PartialEq<[U; N]> for List<T> {
    fn eq(&self, other: &[U; N]) -> bool {
        counted(self.0.len());
        self.0 == *other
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
