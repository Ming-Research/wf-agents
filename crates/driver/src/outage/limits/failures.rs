//! A work's failures by time. The greatest end position in each subtree lets a recovery rule out the whole subtree.

use std::ops::{Bound, RangeBounds};

use decide::Seq;
use work::Time;

use super::Place;
use crate::fork_reads;

pub(super) type Key = (Time, Place);
type Link = Option<Box<Node>>;

#[derive(Debug, Default)]
pub(super) struct Failures(Link);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Failure {
    key: Key,
    end: Seq,
    resets: Option<Time>,
}

#[derive(Debug)]
struct Node {
    failure: Failure,
    earlier: Link,
    later: Link,
    height: usize,
    latest_end: Seq,
}

impl Failures {
    pub(super) fn insert(&mut self, key: Key, end: Seq, resets: Option<Time>) {
        fork_reads::record(|reads| reads.tree_probe_bound += height(&self.0));
        self.0 = Some(Node::insert(self.0.take(), Failure { key, end, resets }));
    }

    pub(super) fn remove(&mut self, key: Key) {
        fork_reads::record(|reads| reads.tree_probe_bound += height(&self.0));
        self.0 = Node::remove(self.0.take(), key);
    }

    pub(super) fn last(&self, after: Seq) -> Option<(Key, Option<Time>)> {
        fork_reads::record(|reads| reads.tree_probe_bound += height(&self.0));
        let mut next = self.0.as_deref();
        while let Some(node) = next {
            probe();
            if node.latest_end < after {
                return None;
            }
            let later = node.later.as_deref();
            if later.is_some_and(|right| right.latest_end >= after) {
                next = later;
            } else if node.failure.end >= after {
                decide::count_read(1);
                return Some((node.failure.key, node.failure.resets));
            } else {
                next = node.earlier.as_deref();
            }
        }
        None
    }

    pub(super) fn first(&self, after: Seq, time: Bound<Time>) -> Option<Time> {
        fork_reads::record(|reads| {
            reads.earliest_searches += 1;
            reads.tree_probe_bound += 3 * height(&self.0);
        });
        let found = self.0.as_deref()?.first(after, (time, Bound::Unbounded))?;
        decide::count_read(1);
        Some(found.key.0)
    }
}

fn height(link: &Link) -> usize {
    // default: an empty subtree has height zero.
    link.as_ref().map_or(0, |node| node.height)
}

fn probe() {
    fork_reads::record(|reads| reads.tree_probes += 1);
}

impl Node {
    fn insert(link: Link, failure: Failure) -> Box<Self> {
        use std::cmp::Ordering::{Equal, Greater, Less};

        let Some(mut node) = link else {
            return Box::new(Self {
                failure,
                earlier: None,
                later: None,
                height: 1,
                latest_end: failure.end,
            });
        };
        probe();
        match failure.key.cmp(&node.failure.key) {
            Less => node.earlier = Some(Self::insert(node.earlier.take(), failure)),
            Greater => node.later = Some(Self::insert(node.later.take(), failure)),
            Equal => node.failure = failure,
        }
        node.balance()
    }

    fn remove(link: Link, key: Key) -> Link {
        use std::cmp::Ordering::{Equal, Greater, Less};

        let mut node = link?;
        probe();
        match key.cmp(&node.failure.key) {
            Less => node.earlier = Self::remove(node.earlier.take(), key),
            Greater => node.later = Self::remove(node.later.take(), key),
            Equal => {
                let Some(later) = node.later.take() else {
                    return node.earlier.take();
                };
                if node.earlier.is_none() {
                    return Some(later);
                }
                (node.failure, node.later) = later.take_first();
            }
        }
        Some(node.balance())
    }

    fn take_first(mut self: Box<Self>) -> (Failure, Link) {
        probe();
        let Some(earlier) = self.earlier.take() else {
            return (self.failure, self.later.take());
        };
        let (first, left) = earlier.take_first();
        self.earlier = left;
        (first, Some(self.balance()))
    }

    fn first(&self, after: Seq, times: (Bound<Time>, Bound<Time>)) -> Option<&Failure> {
        probe();
        if self.latest_end < after {
            return None;
        }
        if times.contains(&self.failure.key.0) {
            if let Some(found) = self.earlier.as_deref().and_then(|left| left.first(after, times)) {
                return Some(found);
            }
            if self.failure.end >= after {
                return Some(&self.failure);
            }
        }
        self.later.as_deref()?.first(after, times)
    }

    fn refresh(&mut self) {
        self.height = 1 + height(&self.earlier).max(height(&self.later));
        self.latest_end = [&self.earlier, &self.later]
            .into_iter()
            .filter_map(|link| link.as_ref().map(|node| node.latest_end))
            .fold(self.failure.end, Seq::max);
    }

    fn balance(mut self: Box<Self>) -> Box<Self> {
        let (left, right) = (height(&self.earlier), height(&self.later));
        if left > right + 1 {
            let mut child = self.earlier.take().expect("the taller subtree exists");
            if height(&child.later) > height(&child.earlier) {
                child = child.rotate_left();
            }
            self.earlier = Some(child);
            return self.rotate_right();
        }
        if right > left + 1 {
            let mut child = self.later.take().expect("the taller subtree exists");
            if height(&child.earlier) > height(&child.later) {
                child = child.rotate_right();
            }
            self.later = Some(child);
            return self.rotate_left();
        }
        self.refresh();
        self
    }

    fn rotate_left(mut self: Box<Self>) -> Box<Self> {
        let mut root = self.later.take().expect("a left rotation has a right child");
        self.later = root.earlier.take();
        self.refresh();
        root.earlier = Some(self);
        root.refresh();
        root
    }

    fn rotate_right(mut self: Box<Self>) -> Box<Self> {
        let mut root = self.earlier.take().expect("a right rotation has a left child");
        self.earlier = root.later.take();
        self.refresh();
        root.later = Some(self);
        root.refresh();
        root
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn check(link: &Link) -> (usize, Seq) {
        let Some(node) = link else {
            return (0, Seq(0));
        };
        let (left, left_end) = check(&node.earlier);
        let (right, right_end) = check(&node.later);
        assert!(left.abs_diff(right) <= 1, "unbalanced at {:?}", node.failure.key);
        let height = 1 + left.max(right);
        let latest_end = node.failure.end.max(left_end).max(right_end);
        assert_eq!((node.height, node.latest_end), (height, latest_end));
        (height, latest_end)
    }

    fn check_endpoints(failures: &Failures, expected: &BTreeMap<Key, (Seq, Option<Time>)>) {
        check(&failures.0);
        for at in [Seq(0), Seq(16), Seq(32), Seq(63), Seq(64)] {
            let latest = expected
                .iter()
                .rev()
                .find(|(_, (end, _))| *end >= at)
                .map(|(&key, &(_, resets))| (key, resets));
            let (found, reads) = fork_reads::count(|| failures.last(at));
            assert_eq!(found, latest);
            assert!(reads.tree_probes <= reads.tree_probe_bound, "{reads:?}");
            for time in [
                Bound::Unbounded,
                Bound::Included(Time(12)),
                Bound::Excluded(Time(12)),
                Bound::Included(Time(29)),
            ] {
                let earliest = expected
                    .iter()
                    .find(|((when, _), (end, _))| *end >= at && (time, Bound::Unbounded).contains(when))
                    .map(|(&(when, _), _)| when);
                let (found, reads) = fork_reads::count(|| failures.first(at, time));
                assert_eq!(found, earliest);
                assert!(reads.tree_probes <= reads.tree_probe_bound, "{reads:?}");
            }
        }
    }

    #[test]
    fn ordered_failure_edits_keep_heights_and_eligible_endpoints() {
        for reverse in [false, true] {
            let mut failures = Failures::default();
            let mut expected = BTreeMap::new();
            let ordered = (0..64).map(|i| if reverse { 63 - i } else { i });
            let key = |i: usize| (Time((i / 2) as u64), (i, 1));
            for i in ordered.clone() {
                let end = Seq((i as u64 * 17) % 64);
                let resets = Some(Time(i as u64 + 100));
                expected.insert(key(i), (end, resets));
                let (_, reads) = fork_reads::count(|| failures.insert(key(i), end, resets));
                assert!(reads.tree_probes <= reads.tree_probe_bound, "{reads:?}");
                check_endpoints(&failures, &expected);
            }
            for i in ordered {
                expected.remove(&key(i));
                let (_, reads) = fork_reads::count(|| failures.remove(key(i)));
                assert!(reads.tree_probes <= reads.tree_probe_bound, "{reads:?}");
                check_endpoints(&failures, &expected);
            }
        }
    }
}
