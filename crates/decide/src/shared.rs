//! Structures that a copy shares whole and a change copies only in part, which the index kept with a work's records is
//! built of ([`crate::KeptIndex`]): every round, ping, call or fork handed out holds a copy of the work, and the next
//! change of the held work's index then copies only the nodes on the path to what changed, not the whole index.
//!
//! [`SharedVec`] is a list only added to, kept in chunks of [`WIDTH`] entries under a tree of nodes of as many children,
//! with its last chunk apart (the persistent vector of Clojure). [`SharedMap`] is an ordered map, a B-tree whose nodes
//! hold at most [`WIDTH`] entries; its values are held in its nodes, and are themselves cheap to copy, as the index's
//! are, being made of these structures. A clone of either copies one pointer; a change copies the nodes from the root
//! to what it changes, each of at most [`WIDTH`] entries, where a copy shares them. Each counts the entries it copies ([`entries_copied`]), so that a test can hold
//! that a change copies as much of a long list or map as of a short one.

use std::borrow::Borrow;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Index;
use std::sync::Arc;

/// How many entries a chunk of a [`SharedVec`] holds, how many children a node of it holds, and how many entries a node
/// of a [`SharedMap`] holds at most.
const WIDTH: usize = 32;

/// The bits of a position that pick an entry of a chunk, or a child of a node of a [`SharedVec`].
const BITS: u32 = 5;

/// How many entries a node of a [`SharedMap`] other than its root holds at least.
const LEAST: usize = WIDTH / 2;

thread_local! {
    /// How many entries the shared structures copied on this thread, as a change of one met a node a copy shares.
    static ENTRIES_COPIED: Cell<u64> = const { Cell::new(0) };
}

/// How many entries the shared structures copied on this thread so far ([`ENTRIES_COPIED`]).
#[doc(hidden)]
pub fn entries_copied() -> u64 {
    ENTRIES_COPIED.with(Cell::get)
}

/// Counts this many entries as copied.
pub(crate) fn count_copied(entries: usize) {
    ENTRIES_COPIED.with(|count| count.set(count.get() + entries as u64));
}

/// The node to be changed, copied where a copy shares it, and then counted as `entries` says of it.
fn unshared<U: Clone>(node: &mut Arc<U>, entries: impl FnOnce(&U) -> usize) -> &mut U {
    if Arc::get_mut(node).is_none() {
        let copied = entries(&**node) as u64;
        ENTRIES_COPIED.with(|count| count.set(count.get() + copied));
    }
    Arc::make_mut(node)
}

/// A list only added to, which a copy shares whole and a push copies only in part: its last chunk, where a copy shares
/// it, and the nodes on the path to the chunk before it, when that one fills.
pub struct SharedVec<T> {
    len: usize,
    /// The level of the root: the lowest bit of a position that picks one of its children.
    shift: u32,
    /// The full chunks before the last, where there are any.
    root: Option<Arc<Node<T>>>,
    /// The last chunk, of one to [`WIDTH`] entries; none in a list with no entry, which so takes no room.
    tail: Option<Arc<Vec<T>>>,
}

/// A node of a [`SharedVec`]'s tree: of full chunks, at the lowest level, or of nodes of the level below.
#[derive(Clone)]
enum Node<T> {
    Chunks(Vec<Arc<Vec<T>>>),
    Nodes(Vec<Arc<Node<T>>>),
}

impl<T> Node<T> {
    /// How many children it holds.
    fn len(&self) -> usize {
        match self {
            Node::Chunks(chunks) => chunks.len(),
            Node::Nodes(nodes) => nodes.len(),
        }
    }
}

/// The node at `level` with one child on each level below it, down to the chunk.
fn path<T>(level: u32, chunk: Arc<Vec<T>>) -> Arc<Node<T>> {
    match level {
        BITS => Arc::new(Node::Chunks(vec![chunk])),
        _ => Arc::new(Node::Nodes(vec![path(level - BITS, chunk)])),
    }
}

/// Puts the chunk after every chunk under the node at `level`, the entry at position `at` being its first: copied on
/// the path where a copy shares it.
fn push_into<T: Clone>(node: &mut Arc<Node<T>>, level: u32, at: usize, chunk: Arc<Vec<T>>) {
    match unshared(node, Node::len) {
        Node::Chunks(chunks) => chunks.push(chunk),
        Node::Nodes(nodes) => match nodes.get_mut((at >> level) & (WIDTH - 1)) {
            Some(child) => push_into(child, level - BITS, at, chunk),
            None => nodes.push(path(level - BITS, chunk)),
        },
    }
}

impl<T: Clone> SharedVec<T> {
    pub fn new() -> Self {
        SharedVec {
            len: 0,
            shift: BITS,
            root: None,
            tail: None,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The last chunk.
    fn last_chunk(&self) -> &[T] {
        // default: a list with no entry has an empty last chunk.
        self.tail.as_deref().map_or(&[][..], Vec::as_slice)
    }

    /// How many entries the full chunks hold, before the last chunk.
    fn tree_len(&self) -> usize {
        self.len - self.last_chunk().len()
    }

    /// The chunk that holds the entry at this position, which is under the length.
    fn chunk(&self, i: usize) -> &[T] {
        if i >= self.tree_len() {
            return self.last_chunk();
        }
        // default: a list with no full chunk holds every entry in its last chunk, read above.
        let Some(mut node) = self.root.as_deref() else {
            return &[];
        };
        let mut level = self.shift;
        loop {
            let k = (i >> level) & (WIDTH - 1);
            match node {
                // default: a position under the length is in a chunk of the tree, as it was pushed there.
                Node::Chunks(chunks) => return chunks.get(k).map_or(&[][..], |chunk| chunk.as_slice()),
                Node::Nodes(nodes) => match nodes.get(k) {
                    Some(child) => node = &**child,
                    // default: as above.
                    None => return &[],
                },
            }
            level -= BITS;
        }
    }

    pub fn get(&self, i: usize) -> Option<&T> {
        if i >= self.len {
            return None;
        }
        self.chunk(i).get(i % WIDTH)
    }

    pub fn first(&self) -> Option<&T> {
        self.get(0)
    }

    pub fn last(&self) -> Option<&T> {
        self.last_chunk().last()
    }

    /// Puts the entry after every other.
    pub fn push(&mut self, entry: T) {
        let at = self.tree_len();
        if self.last_chunk().len() == WIDTH
            && let Some(full) = self.tail.take()
        {
            match &mut self.root {
                None => self.root = Some(path(BITS, full)),
                // The tree at its level is full: it grows a level.
                Some(root) if at == 1 << (self.shift + BITS) => {
                    let new = Node::Nodes(vec![root.clone(), path(self.shift, full)]);
                    *root = Arc::new(new);
                    self.shift += BITS;
                }
                Some(root) => push_into(root, self.shift, at, full),
            }
        }
        let tail = self.tail.get_or_insert_with(|| Arc::new(Vec::new()));
        unshared(tail, Vec::len).push(entry);
        self.len += 1;
    }

    /// The whole list, as a part of it.
    pub fn all(&self) -> Part<'_, T> {
        Part {
            list: Some(self),
            start: 0,
            end: self.len,
        }
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &T> + '_ {
        self.all().iter()
    }

    /// How many entries, from the first, the predicate holds of: the list is in the order that makes it hold of a first
    /// part of it and of none after.
    pub fn partition_point(&self, holds: impl Fn(&T) -> bool) -> usize {
        self.all().partition_point(holds)
    }
}

impl<T: Clone> Default for SharedVec<T> {
    fn default() -> Self {
        SharedVec::new()
    }
}

impl<T> Clone for SharedVec<T> {
    fn clone(&self) -> Self {
        SharedVec {
            len: self.len,
            shift: self.shift,
            root: self.root.clone(),
            tail: self.tail.clone(),
        }
    }
}

impl<T: Clone + PartialEq> PartialEq for SharedVec<T> {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && self.iter().eq(other.iter())
    }
}

impl<T: Clone + Eq> Eq for SharedVec<T> {}

impl<T: Clone + fmt::Debug> fmt::Debug for SharedVec<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T: Clone> Index<usize> for SharedVec<T> {
    type Output = T;

    fn index(&self, i: usize) -> &T {
        match self.get(i) {
            Some(entry) => entry,
            None => panic!("position {i} is past the {} entries of the list", self.len),
        }
    }
}

impl<T: Clone> Extend<T> for SharedVec<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, entries: I) {
        for entry in entries {
            self.push(entry);
        }
    }
}

impl<T: Clone> FromIterator<T> for SharedVec<T> {
    fn from_iter<I: IntoIterator<Item = T>>(entries: I) -> Self {
        let mut list = SharedVec::new();
        list.extend(entries);
        list
    }
}

/// The list of these entries in their order, built whole: its full chunks, the last apart, and the nodes over them
/// level by level, each but the last of a level full, as pushing them one by one would build it. The entries are moved,
/// not copied, and a list of no more than one chunk keeps the vector it is given as its last chunk.
impl<T: Clone> From<Vec<T>> for SharedVec<T> {
    fn from(entries: Vec<T>) -> Self {
        let len = entries.len();
        if len == 0 {
            return SharedVec::new();
        }
        if len <= WIDTH {
            return SharedVec {
                len,
                shift: BITS,
                root: None,
                tail: Some(Arc::new(entries)),
            };
        }
        let mut entries = entries.into_iter();
        let chunks = (len - 1) / WIDTH;
        let chunks: Vec<Arc<Vec<T>>> = (0..chunks)
            .map(|_| Arc::new(entries.by_ref().take(WIDTH).collect()))
            .collect();
        let tail: Vec<T> = entries.collect();
        let mut shift = BITS;
        let mut level: Vec<Arc<Node<T>>> = in_groups(chunks).map(|chunks| Arc::new(Node::Chunks(chunks))).collect();
        while level.len() > 1 {
            level = in_groups(level).map(|nodes| Arc::new(Node::Nodes(nodes))).collect();
            shift += BITS;
        }
        SharedVec {
            len,
            shift,
            root: level.pop(),
            tail: Some(Arc::new(tail)),
        }
    }
}

/// These, in their order, moved into groups of [`WIDTH`], the last of what is left.
fn in_groups<X>(items: Vec<X>) -> impl Iterator<Item = Vec<X>> {
    let groups = items.len().div_ceil(WIDTH);
    let mut items = items.into_iter();
    (0..groups).map(move |_| items.by_ref().take(WIDTH).collect())
}

/// The entries of a [`SharedVec`] from one position up to another, as a slice is of a vector; or none.
pub struct Part<'a, T> {
    list: Option<&'a SharedVec<T>>,
    start: usize,
    end: usize,
}

impl<T> Clone for Part<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Part<'_, T> {}

impl<'a, T: Clone> Part<'a, T> {
    /// No entries.
    pub fn none() -> Self {
        Part {
            list: None,
            start: 0,
            end: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.end - self.start
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    pub fn get(&self, k: usize) -> Option<&'a T> {
        if k >= self.len() {
            return None;
        }
        self.list?.get(self.start + k)
    }

    pub fn first(&self) -> Option<&'a T> {
        self.get(0)
    }

    pub fn last(&self) -> Option<&'a T> {
        self.len().checked_sub(1).and_then(|k| self.get(k))
    }

    /// Its first `n` entries, or all where it has fewer.
    pub fn take(&self, n: usize) -> Self {
        Part {
            end: self.start + n.min(self.len()),
            ..*self
        }
    }

    /// Its entries after the first `n`, or none where it has fewer.
    pub fn skip(&self, n: usize) -> Self {
        Part {
            start: self.start + n.min(self.len()),
            ..*self
        }
    }

    /// How many entries, from the first, the predicate holds of: the part is in the order that makes it hold of a first
    /// part of it and of none after.
    pub fn partition_point(&self, holds: impl Fn(&T) -> bool) -> usize {
        let (mut low, mut high) = (0, self.len());
        while low < high {
            let middle = low + (high - low) / 2;
            match self.get(middle) {
                Some(entry) if holds(entry) => low = middle + 1,
                _ => high = middle,
            }
        }
        low
    }

    /// The position of the entry whose key is this one, as a sorted slice's `binary_search_by_key` finds it; where none
    /// is, the position it would take.
    pub fn binary_search_by_key<B: Ord>(&self, key: &B, of: impl Fn(&T) -> B) -> Result<usize, usize> {
        let k = self.partition_point(|entry| of(entry) < *key);
        match self.get(k) {
            Some(entry) if of(entry) == *key => Ok(k),
            _ => Err(k),
        }
    }

    /// Its entries in order, a chunk at a time.
    pub fn iter(self) -> impl DoubleEndedIterator<Item = &'a T> + 'a {
        let Part { list, start, end } = self;
        let chunks = match list {
            Some(_) if start < end => start / WIDTH..(end - 1) / WIDTH + 1,
            _ => 0..0,
        };
        chunks.flat_map(move |k| {
            let first = k * WIDTH;
            // default: a part of no list has no chunk, and no position to read one at.
            let chunk: &'a [T] = list.map_or(&[][..], |list| list.chunk(first));
            let from = start.saturating_sub(first).min(chunk.len());
            let to = (end - first).min(chunk.len());
            chunk[from..to].iter()
        })
    }
}

impl<T: Clone> Index<usize> for Part<'_, T> {
    type Output = T;

    fn index(&self, k: usize) -> &T {
        match self.get(k) {
            Some(entry) => entry,
            None => panic!("position {k} is past the {} entries of the part", self.len()),
        }
    }
}

impl<T: Clone + fmt::Debug> fmt::Debug for Part<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// An ordered map, which a copy shares whole and a change copies only in part: the nodes from its root to the key it
/// inserts, changes or removes, where a copy shares them, and a node beside one of them that a removal joins to it or
/// takes an entry from.
pub struct SharedMap<K, V> {
    root: Option<Arc<MapNode<K, V>>>,
    len: usize,
}

/// A node of a [`SharedMap`]: of entries, at the lowest level, or of the nodes of the level below, each with the least
/// key under it. Every node but the root holds from [`LEAST`] to [`WIDTH`] of them, and the root at least one.
#[derive(Clone)]
enum MapNode<K, V> {
    Entries(Vec<(K, V)>),
    Nodes(Vec<Child<K, V>>),
}

/// A node of the level below, with the least key under it.
type Child<K, V> = (K, Arc<MapNode<K, V>>);

impl<K, V> MapNode<K, V> {
    /// How many entries or nodes it holds.
    fn len(&self) -> usize {
        match self {
            MapNode::Entries(entries) => entries.len(),
            MapNode::Nodes(nodes) => nodes.len(),
        }
    }

    /// The least key under it, where it holds any.
    fn least(&self) -> Option<&K> {
        match self {
            MapNode::Entries(entries) => entries.first().map(|(key, _)| key),
            MapNode::Nodes(nodes) => nodes.first().map(|(key, _)| key),
        }
    }
}

impl<K: Clone, V> MapNode<K, V> {
    /// Puts the entries or nodes of the node beside it after its own: both are of one level, so both hold entries or
    /// both nodes.
    fn append(&mut self, after: MapNode<K, V>) {
        match (self, after) {
            (MapNode::Entries(own), MapNode::Entries(after)) => own.extend(after),
            (MapNode::Nodes(own), MapNode::Nodes(after)) => own.extend(after),
            _ => unreachable!("two nodes of one level of the tree both hold entries or both hold nodes"),
        }
    }

    /// Takes its second half out, as a node of its own with its least key, where it holds more than [`WIDTH`].
    fn split(&mut self) -> Option<Child<K, V>> {
        if self.len() <= WIDTH {
            return None;
        }
        let half = self.len() / 2;
        let after = match self {
            MapNode::Entries(entries) => MapNode::Entries(entries.split_off(half)),
            MapNode::Nodes(nodes) => MapNode::Nodes(nodes.split_off(half)),
        };
        let least = after.least()?.clone();
        Some((least, Arc::new(after)))
    }
}

/// The position among the nodes of the one the key is under: the last whose least key is not above it, or the first.
fn under<K: Borrow<Q>, Q: Ord + ?Sized, N>(nodes: &[(K, N)], key: &Q) -> usize {
    nodes
        .partition_point(|(least, _)| least.borrow() <= key)
        .saturating_sub(1)
}

/// Puts the value under the key in the node, copied on the path where a copy shares it: whether the key is new, and the
/// second half of the node where it grew past [`WIDTH`].
fn insert_in<K: Ord + Clone, V: Clone>(node: &mut Arc<MapNode<K, V>>, key: K, value: V) -> (bool, Option<Child<K, V>>) {
    let node = unshared(node, MapNode::len);
    let new = match node {
        MapNode::Entries(entries) => match entries.binary_search_by(|(own, _)| own.cmp(&key)) {
            Ok(i) => {
                entries[i].1 = value;
                false
            }
            Err(i) => {
                entries.insert(i, (key, value));
                true
            }
        },
        MapNode::Nodes(nodes) => {
            let i = under(nodes, &key);
            if key < nodes[i].0 {
                nodes[i].0 = key.clone();
            }
            let (new, after) = insert_in(&mut nodes[i].1, key, value);
            if let Some(after) = after {
                nodes.insert(i + 1, after);
            }
            new
        }
    };
    (new, node.split())
}

/// Takes the key out of the node, which holds it, copied on the path where a copy shares it; a node under it left with
/// fewer than [`LEAST`] is joined to the one beside it, or takes entries from it.
fn remove_in<K: Ord + Clone + Borrow<Q>, Q: Ord + ?Sized, V: Clone>(node: &mut Arc<MapNode<K, V>>, key: &Q) {
    match unshared(node, MapNode::len) {
        MapNode::Entries(entries) => {
            // default: the node holds the key, as the map found it before taking it out: one that did not would have
            // nothing to take out.
            if let Ok(i) = entries.binary_search_by(|(own, _)| own.borrow().cmp(key)) {
                entries.remove(i);
            }
        }
        MapNode::Nodes(nodes) => {
            let i = under(nodes, key);
            remove_in(&mut nodes[i].1, key);
            if let Some(least) = nodes[i].1.least().cloned() {
                nodes[i].0 = least;
            }
            if nodes[i].1.len() < LEAST {
                rebalance(nodes, i);
            }
        }
    }
}

/// Joins the node at this position, left with fewer than [`LEAST`], to the one beside it, or, where the two hold more
/// than [`WIDTH`], shares their entries out between them: the node beside it is copied where a copy shares it.
fn rebalance<K: Ord + Clone, V: Clone>(nodes: &mut Vec<Child<K, V>>, i: usize) {
    if nodes.len() < 2 {
        return;
    }
    let first = if i + 1 < nodes.len() { i } else { i - 1 };
    let (_, after) = nodes.remove(first + 1);
    // default: a node a copy shares is copied, and counted, in place of being taken whole.
    let after = Arc::try_unwrap(after).unwrap_or_else(|shared| {
        let copied = shared.len() as u64;
        ENTRIES_COPIED.with(|count| count.set(count.get() + copied));
        (*shared).clone()
    });
    let joined = unshared(&mut nodes[first].1, MapNode::len);
    joined.append(after);
    let half = joined.split();
    if let Some(least) = joined.least().cloned() {
        nodes[first].0 = least;
    }
    if let Some(half) = half {
        nodes.insert(first + 1, half);
    }
}

impl<K: Ord + Clone, V: Clone> SharedMap<K, V> {
    pub fn new() -> Self {
        SharedMap { root: None, len: 0 }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get<Q: Ord + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        let mut node = self.root.as_deref()?;
        loop {
            match node {
                MapNode::Entries(entries) => {
                    // default: a key the map does not hold has no value.
                    let i = entries.binary_search_by(|(own, _)| own.borrow().cmp(key)).ok()?;
                    return Some(&entries[i].1);
                }
                MapNode::Nodes(nodes) => node = &*nodes[under(nodes, key)].1,
            }
        }
    }

    pub fn contains_key<Q: Ord + ?Sized>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        self.get(key).is_some()
    }

    /// The value of the key, to be changed, copied with the nodes on the path to it where a copy shares them; none,
    /// with nothing copied, where the map does not hold the key.
    pub fn get_mut<Q: Ord + ?Sized>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        self.get(key)?;
        let mut node = self.root.as_mut()?;
        loop {
            match unshared(node, MapNode::len) {
                MapNode::Entries(entries) => {
                    // default: as in `get`, which found the key above.
                    let i = entries.binary_search_by(|(own, _)| own.borrow().cmp(key)).ok()?;
                    return Some(&mut entries[i].1);
                }
                MapNode::Nodes(nodes) => {
                    let i = under(nodes, key);
                    node = &mut nodes[i].1;
                }
            }
        }
    }

    /// Puts the value under the key, in place of the one it held: whether the key is new.
    pub fn insert(&mut self, key: K, value: V) -> bool {
        let new = match &mut self.root {
            None => {
                self.root = Some(Arc::new(MapNode::Entries(vec![(key, value)])));
                true
            }
            Some(root) => {
                let (new, after) = insert_in(root, key, value);
                if let Some(after) = after
                    && let Some(least) = root.least().cloned()
                {
                    *root = Arc::new(MapNode::Nodes(vec![(least, root.clone()), after]));
                }
                new
            }
        };
        self.len += usize::from(new);
        new
    }

    /// The value of the key, to be changed, put in as the default where the map does not hold the key.
    pub fn get_or_default(&mut self, key: K) -> &mut V
    where
        V: Default,
    {
        if !self.contains_key(&key) {
            self.insert(key.clone(), V::default());
        }
        self.get_mut(&key).expect("held or put in above")
    }

    /// Takes the key out: whether the map held it. Nothing is copied where it did not.
    pub fn remove<Q: Ord + ?Sized>(&mut self, key: &Q) -> bool
    where
        K: Borrow<Q>,
    {
        if !self.contains_key(key) {
            return false;
        }
        if let Some(root) = self.root.as_mut() {
            remove_in(root, key);
        }
        self.len -= 1;
        // A root left with one node gives way to it, and one left with nothing to none.
        loop {
            match self.root.as_deref() {
                Some(MapNode::Nodes(nodes)) if nodes.len() == 1 => {
                    let only = nodes[0].1.clone();
                    self.root = Some(only);
                }
                Some(MapNode::Entries(entries)) if entries.is_empty() => {
                    self.root = None;
                    break;
                }
                _ => break,
            }
        }
        true
    }

    /// The keys with their values, in the order of the keys.
    pub fn iter(&self) -> MapIter<'_, K, V> {
        let mut iter = MapIter {
            nodes: Vec::new(),
            entries: Default::default(),
        };
        match self.root.as_deref() {
            Some(MapNode::Entries(entries)) => iter.entries = entries.iter(),
            Some(MapNode::Nodes(nodes)) => iter.nodes.push(nodes.iter()),
            None => {}
        }
        iter
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> + '_ {
        self.iter().map(|(key, _)| key)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> + '_ {
        self.iter().map(|(_, value)| value)
    }
}

/// The keys of a [`SharedMap`] with their values, in the order of the keys: the nodes still to be gone through, level by
/// level, and the entries of the lowest node gone into.
pub struct MapIter<'a, K, V> {
    nodes: Vec<std::slice::Iter<'a, Child<K, V>>>,
    entries: std::slice::Iter<'a, (K, V)>,
}

impl<'a, K, V> Iterator for MapIter<'a, K, V> {
    type Item = (&'a K, &'a V);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some((key, value)) = self.entries.next() {
                return Some((key, value));
            }
            let level = self.nodes.last_mut()?;
            match level.next() {
                None => {
                    self.nodes.pop();
                }
                Some((_, node)) => match &**node {
                    MapNode::Entries(entries) => self.entries = entries.iter(),
                    MapNode::Nodes(nodes) => self.nodes.push(nodes.iter()),
                },
            }
        }
    }
}

impl<K: Ord + Clone, V: Clone> Default for SharedMap<K, V> {
    fn default() -> Self {
        SharedMap::new()
    }
}

impl<K, V> Clone for SharedMap<K, V> {
    fn clone(&self) -> Self {
        SharedMap {
            root: self.root.clone(),
            len: self.len,
        }
    }
}

impl<K: Ord + Clone, V: Clone + PartialEq> PartialEq for SharedMap<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && self.iter().eq(other.iter())
    }
}

impl<K: Ord + Clone, V: Clone + Eq> Eq for SharedMap<K, V> {}

impl<K: Ord + Clone + fmt::Debug, V: Clone + fmt::Debug> fmt::Debug for SharedMap<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl<K: Ord + Clone + Borrow<Q>, Q: Ord + ?Sized, V: Clone> Index<&Q> for SharedMap<K, V> {
    type Output = V;

    fn index(&self, key: &Q) -> &V {
        self.get(key).expect("a key the map holds")
    }
}

/// The map of these keys and values, the last of a key given standing.
impl<K: Ord + Clone, V: Clone> FromIterator<(K, V)> for SharedMap<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Self {
        entries.into_iter().collect::<BTreeMap<K, V>>().into()
    }
}

/// Of these, in their order, groups of at most [`WIDTH`], as even as they can be: each holds at least [`LEAST`] where
/// there are two or more.
fn grouped<X>(items: Vec<X>) -> Vec<Vec<X>> {
    let groups = items.len().div_ceil(WIDTH);
    let mut items = items.into_iter();
    (0..groups)
        .map(|k| {
            let size = items.len() / (groups - k);
            items.by_ref().take(size).collect()
        })
        .collect()
}

/// The map of the keys and values of this one, built whole: its lowest nodes from the entries in the order of the keys,
/// and the nodes over them level by level, each of as many as the others of its level, to one or two.
impl<K: Ord + Clone, V: Clone> From<BTreeMap<K, V>> for SharedMap<K, V> {
    fn from(map: BTreeMap<K, V>) -> Self {
        let len = map.len();
        let entries: Vec<(K, V)> = map.into_iter().collect();
        let mut level: Vec<Child<K, V>> = (grouped(entries).into_iter())
            .filter_map(|entries| {
                let least = entries.first()?.0.clone();
                Some((least, Arc::new(MapNode::Entries(entries))))
            })
            .collect();
        while level.len() > 1 {
            level = (grouped(level).into_iter())
                .filter_map(|nodes| {
                    let least = nodes.first()?.0.clone();
                    Some((least, Arc::new(MapNode::Nodes(nodes))))
                })
                .collect();
        }
        SharedMap {
            root: level.pop().map(|(_, root)| root),
            len,
        }
    }
}
