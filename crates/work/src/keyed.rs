//! A map that keeps the order its keys came in ([`Keyed`]): what a work keeps by a key that is no place of its records,
//! as what each round was given and what came back of it by the run and the round, or what each call is and what it
//! answered by the call, may come in an order its keys do not give, as calls are answered in another order than they
//! were made. The store keeps what comes after the key it holds last, in the order the keys came, so that a save reads
//! no more of what it holds than where it ends (principle what-grows-is-read-in-bounded-parts).

use std::borrow::Borrow;
use std::collections::{BTreeMap, btree_map};
use std::ops::{Deref, RangeBounds};

use decide::count_read;

/// A map read as a [`BTreeMap`], which also keeps the order its keys came in: a key inserted comes after every key
/// before it, and is inserted once, as the store keeps each row once; a key taken out leaves the order, and comes last
/// where it is inserted again. Two are equal where their maps are, whatever order their keys came in, as a work read
/// from the store is equal to the work it was kept from.
pub struct Keyed<K, V> {
    map: BTreeMap<K, V>,
    /// Each key, by the number of its coming, counted from nought.
    order: BTreeMap<u64, K>,
    /// The number of each key's coming.
    came: BTreeMap<K, u64>,
    /// The number the next key that comes is given.
    next: u64,
}

impl<K: Ord + Clone, V> Keyed<K, V> {
    /// A map that holds nothing.
    pub fn new() -> Self {
        Keyed {
            map: BTreeMap::new(),
            order: BTreeMap::new(),
            came: BTreeMap::new(),
            next: 0,
        }
    }

    /// Writes the value under a key the map does not hold, which comes last. A key it holds keeps where it came and is
    /// written over, which a build for debugging refuses: what is kept once is not written again, and the store would
    /// not keep the new value; gives the value it held, where it held one.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        debug_assert!(!self.came.contains_key(&key), "a key is inserted once");
        if !self.came.contains_key(&key) {
            self.order.insert(self.next, key.clone());
            self.came.insert(key.clone(), self.next);
            self.next += 1;
        }
        self.map.insert(key, value)
    }

    /// Takes the key and its value out; gives the value, where the map held one.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        if let Some(came) = self.came.remove(key) {
            self.order.remove(&came);
        }
        self.map.remove(key)
    }

    /// Takes every key and its value out.
    pub fn clear(&mut self) {
        *self = Keyed::new();
    }

    /// The key that came last, with its value, counted as read; none where the map holds none.
    pub fn last_came(&self) -> Option<(&K, &V)> {
        let (_, key) = self.order.last_key_value()?;
        let last = self.map.get_key_value(key);
        count_read(usize::from(last.is_some()));
        last
    }

    /// Each key with its value, in the order the keys came, each counted as read as it is given.
    pub fn in_order(&self) -> impl Iterator<Item = (&K, &V)> {
        (self.order.values())
            .filter_map(|key| self.map.get_key_value(key))
            .inspect(|_| count_read(1))
    }

    /// Each key that came after this one, with its value, in the order the keys came, each counted as read as it is
    /// given; none where the map does not hold the key.
    pub fn after(&self, key: &K) -> Option<impl Iterator<Item = (&K, &V)>> {
        let came = *self.came.get(key)?;
        let later = self.order.range(came + 1..).map(|(_, key)| key);
        Some(
            later
                .filter_map(|key| self.map.get_key_value(key))
                .inspect(|_| count_read(1)),
        )
    }

    /// How many keys it holds, which reads none of them.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// The value of the key, counted as read where it holds one.
    pub fn get<Q: Ord + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        let value = self.map.get(key);
        count_read(usize::from(value.is_some()));
        value
    }

    pub fn get_key_value<Q: Ord + ?Sized>(&self, key: &Q) -> Option<(&K, &V)>
    where
        K: Borrow<Q>,
    {
        let entry = self.map.get_key_value(key);
        count_read(usize::from(entry.is_some()));
        entry
    }

    /// Whether it holds the key, which reads one entry where it does.
    pub fn contains_key<Q: Ord + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.get(key).is_some()
    }

    /// The entries in the range of keys, in the order of the keys, each counted as read as it is given.
    pub fn range<Q: Ord + ?Sized, R: RangeBounds<Q>>(&self, range: R) -> impl DoubleEndedIterator<Item = (&K, &V)>
    where
        K: Borrow<Q>,
    {
        self.map.range(range).inspect(|_| count_read(1))
    }
}

impl<K: Ord + Clone, V> Default for Keyed<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

/// Every entry of the map is counted as read ([`decide::entries_read`]).
impl<K, V> Deref for Keyed<K, V> {
    type Target = BTreeMap<K, V>;

    fn deref(&self) -> &BTreeMap<K, V> {
        count_read(self.map.len());
        &self.map
    }
}

/// A copy reads every entry, each counted as read.
impl<K: Clone, V: Clone> Clone for Keyed<K, V> {
    fn clone(&self) -> Self {
        count_read(self.map.len());
        Keyed {
            map: self.map.clone(),
            order: self.order.clone(),
            came: self.came.clone(),
            next: self.next,
        }
    }
}

/// A comparison reads every entry of both maps, each counted as read.
impl<K: PartialEq, V: PartialEq> PartialEq for Keyed<K, V> {
    fn eq(&self, other: &Self) -> bool {
        count_read(self.map.len() + other.map.len());
        self.map == other.map
    }
}

impl<K: Eq, V: Eq> Eq for Keyed<K, V> {}

impl<K: PartialEq, V: PartialEq> PartialEq<BTreeMap<K, V>> for Keyed<K, V> {
    fn eq(&self, other: &BTreeMap<K, V>) -> bool {
        count_read(self.map.len());
        &self.map == other
    }
}

/// Every entry is counted as read.
impl<K: std::fmt::Debug, V: std::fmt::Debug> std::fmt::Debug for Keyed<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        count_read(self.map.len());
        self.map.fmt(f)
    }
}

/// The keys come in the order the iterator gives them.
impl<K: Ord + Clone, V> FromIterator<(K, V)> for Keyed<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Self {
        let mut keyed = Keyed::new();
        for (key, value) in entries {
            keyed.insert(key, value);
        }
        keyed
    }
}

/// The keys come in the order of the map's keys.
impl<K: Ord + Clone, V> From<BTreeMap<K, V>> for Keyed<K, V> {
    fn from(map: BTreeMap<K, V>) -> Self {
        map.into_iter().collect()
    }
}

/// In the keys' order, as the map is read, every entry counted as read.
impl<'a, K, V> IntoIterator for &'a Keyed<K, V> {
    type Item = (&'a K, &'a V);
    type IntoIter = btree_map::Iter<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        count_read(self.map.len());
        self.map.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The keys come in the order they were inserted, whatever their order as keys: a key taken out leaves the order and
    // comes last where it is inserted again, and what came after a key is read from it. Two maps holding the same
    // entries are equal, whatever order their keys came in. Fails where the order is the keys' own.
    #[test]
    fn the_keys_come_in_the_order_they_were_inserted_and_the_map_is_read_as_a_map() {
        let mut keyed: Keyed<u32, &str> = Keyed::new();
        keyed.insert(3, "three");
        keyed.insert(1, "one");
        keyed.insert(2, "two");
        let order: Vec<u32> = keyed.in_order().map(|(key, _)| *key).collect();
        assert_eq!(order, [3, 1, 2]);
        assert_eq!(keyed.last_came(), Some((&2, &"two")));
        assert_eq!(keyed.get(&3), Some(&"three"));
        let after: Vec<u32> = keyed.after(&1).expect("1 is held").map(|(key, _)| *key).collect();
        assert_eq!(after, [2]);
        assert!(keyed.after(&9).is_none(), "a key not held");
        keyed.remove(&1);
        keyed.insert(1, "one again");
        let order: Vec<u32> = keyed.in_order().map(|(key, _)| *key).collect();
        assert_eq!(order, [3, 2, 1]);
        let same: Keyed<u32, &str> = BTreeMap::from([(1, "one again"), (2, "two"), (3, "three")]).into();
        assert_eq!(keyed, same);
        let keys: Vec<u32> = (&keyed).into_iter().map(|(key, _)| *key).collect();
        assert_eq!(keys, [1, 2, 3], "read as a map, in the keys' order");
    }
}
