//! Where each item stands among the others: the order the free slots of its project go in, whether it is on hold, and
//! whether it is in the running scope. Each is a function of the items as they stand, of which of them have ended and of
//! which are open, and nothing else: the driver, the page's reads and the command line all read them here, so that no
//! copy of a rule is kept beside another.
//!
//! - The order of an item's dependencies is its own ([`Item::order`]): the order of its siblings among those it depends
//!   on. A project's order is a walk from its root down through each item's dependencies in their order, each item
//!   taking the place of the first time the walk reaches it: an item several items depend on takes the earliest of their
//!   places. An item that has ended stands in no order.
//! - What one project does never starts or holds another's: of the items that depend on an item, only those of its own
//!   project that have not ended count for both rules below.
//! - An item is on hold where it was put on hold itself, or, not having ended, where it has such dependents and every one
//!   is on hold: the hold comes from the item put on hold that the first of them, by number, has it from.
//! - An item is in the running scope where it is open, or one of those dependents is in the scope and not on hold.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::{Item, ItemNumber};

/// Where an item stands as to running: what the engine writes into its work, as the value of the datum whose source
/// holds back rounds (`running`), and the reason it gives with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemStanding {
    /// It is in the running scope and not on hold: its work goes on.
    Running,
    /// It is on hold: put on hold itself, or by every item of its project that depends on it ([`Items::hold_of`]).
    OnHold(Hold),
    /// It is outside the running scope: it is not open and no running item of its project depends on it.
    Out,
}

/// Why an item is on hold: the item that was put on hold, itself or one that depends on it, and the reason given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hold {
    pub from: ItemNumber,
    pub reason: String,
}

/// What the rules here read of the items besides each item itself: which depend on each, which of each one's
/// dependencies have not ended, and which have ended. Whoever holds the items keeps it, one item at a time as each
/// changes ([`Index::keep`]), so that reading where items stand costs nothing for the items that have ended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Index {
    /// The items that depend on each item, in the order of their numbers.
    dependents: BTreeMap<ItemNumber, Vec<ItemNumber>>,
    ended: BTreeSet<ItemNumber>,
    /// The items held that have not ended.
    unended: BTreeSet<ItemNumber>,
    of_item: BTreeMap<ItemNumber, Indexed>,
}

/// What the index keeps of one item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Indexed {
    depends_on: Vec<ItemNumber>,
    order: Vec<ItemNumber>,
    /// Those of `order` that have not ended.
    live: Vec<ItemNumber>,
}

impl Index {
    /// Brings the index to what the item is now, and whether it has ended.
    pub fn keep(&mut self, item: &Item, ended: bool) {
        let number = item.number;
        let was = self.of_item.get(&number);
        let flipped = self.ended.contains(&number) != ended;
        let same = was.is_some_and(|was| was.depends_on == item.depends_on && was.order == item.order);
        if same && !flipped {
            return;
        }
        if flipped {
            match ended {
                true => self.ended.insert(number),
                false => self.ended.remove(&number),
            };
        }
        match ended {
            true => self.unended.remove(&number),
            false => self.unended.insert(number),
        };
        if !same {
            // default: an item new to the index depended on nothing and ordered nothing before.
            let was = self.of_item.remove(&number).unwrap_or_default();
            self.depend(number, &was.depends_on, &item.depends_on);
            let kept = Indexed {
                depends_on: item.depends_on.clone(),
                order: item.order.clone(),
                live: self.live(&item.order),
            };
            self.of_item.insert(number, kept);
        }
        if flipped {
            self.refresh_dependents(number);
        }
    }

    /// The items that depend on this one, in the order of their numbers.
    pub fn dependents(&self, number: ItemNumber) -> &[ItemNumber] {
        // default: nothing depends on an item with no list of dependents.
        self.dependents.get(&number).map_or(&[], Vec::as_slice)
    }

    /// Holds the item no longer.
    pub fn remove(&mut self, number: ItemNumber) {
        // default: an item the index does not hold depended on nothing.
        let was = self.of_item.remove(&number).unwrap_or_default();
        self.depend(number, &was.depends_on, &[]);
        self.ended.remove(&number);
        self.unended.remove(&number);
        self.refresh_dependents(number);
    }

    fn depend(&mut self, number: ItemNumber, from: &[ItemNumber], to: &[ItemNumber]) {
        for on in from {
            if let Some(dependents) = self.dependents.get_mut(on) {
                dependents.retain(|dependent| *dependent != number);
                // No empty list is kept, so that an index kept a change at a time equals one built afresh.
                if dependents.is_empty() {
                    self.dependents.remove(on);
                }
            }
        }
        for on in to {
            let dependents = self.dependents.entry(*on).or_default();
            if let Err(at) = dependents.binary_search(&number) {
                dependents.insert(at, number);
            }
        }
    }

    fn live(&self, order: &[ItemNumber]) -> Vec<ItemNumber> {
        order.iter().filter(|on| !self.ended.contains(on)).copied().collect()
    }

    /// Works out again the dependencies not ended of each item that depends on this one.
    fn refresh_dependents(&mut self, number: ItemNumber) {
        // default: nothing depends on an item with no list of dependents.
        for dependent in self.dependents.get(&number).cloned().unwrap_or_default() {
            let Some(order) = self.of_item.get(&dependent).map(|kept| kept.order.clone()) else {
                continue;
            };
            let live = self.live(&order);
            if let Some(kept) = self.of_item.get_mut(&dependent) {
                kept.live = live;
            }
        }
    }
}

/// Finds an item by its number.
type Lookup<'a> = Box<dyn Fn(ItemNumber) -> Option<&'a Item> + 'a>;

/// The items, as they stand, read for where each stands among the others.
pub struct Items<'a> {
    lookup: Lookup<'a>,
    index: Cow<'a, Index>,
    /// The items open in the running scope.
    open: Cow<'a, BTreeSet<ItemNumber>>,
    holds: RefCell<BTreeMap<ItemNumber, Option<Hold>>>,
    scoped: RefCell<BTreeMap<ItemNumber, bool>>,
}

impl<'a> Items<'a> {
    /// The items, those of the numbers `ended` having ended and those of the numbers `open` being open in the running
    /// scope.
    pub fn new(
        items: impl IntoIterator<Item = &'a Item>,
        ended: BTreeSet<ItemNumber>,
        open: BTreeSet<ItemNumber>,
    ) -> Items<'a> {
        let items: BTreeMap<ItemNumber, &Item> = items.into_iter().map(|item| (item.number, item)).collect();
        let mut index = Index {
            ended,
            ..Index::default()
        };
        for item in items.values() {
            let has_ended = index.ended.contains(&item.number);
            index.keep(item, has_ended);
        }
        Items::of(
            Box::new(move |number| items.get(&number).copied()),
            Cow::Owned(index),
            Cow::Owned(open),
        )
    }

    /// The items `lookup` finds, with the index kept of them and the items open in the running scope.
    pub fn kept(
        lookup: impl Fn(ItemNumber) -> Option<&'a Item> + 'a,
        index: &'a Index,
        open: &'a BTreeSet<ItemNumber>,
    ) -> Items<'a> {
        Items::of(Box::new(lookup), Cow::Borrowed(index), Cow::Borrowed(open))
    }

    fn of(lookup: Lookup<'a>, index: Cow<'a, Index>, open: Cow<'a, BTreeSet<ItemNumber>>) -> Items<'a> {
        Items {
            lookup,
            index,
            open,
            holds: RefCell::new(BTreeMap::new()),
            scoped: RefCell::new(BTreeMap::new()),
        }
    }

    /// The item of this number, as it stands; none where the items hold no such item.
    pub fn item(&self, item: ItemNumber) -> Option<&'a Item> {
        (self.lookup)(item)
    }

    /// Whether the item has ended.
    pub fn ended(&self, item: ItemNumber) -> bool {
        self.index.ended.contains(&item)
    }

    /// The items this one depends on that have not ended, in its order of them.
    pub fn siblings(&self, parent: ItemNumber) -> Vec<ItemNumber> {
        match self.index.of_item.get(&parent) {
            Some(kept) => kept.live.clone(),
            None => Vec::new(),
        }
    }

    /// The place of each item of the root's project that has not ended, counting from zero: the walk from the root
    /// down through each item's dependencies of the same project in their order, each taking the place of the first
    /// time the walk reaches it, and after them, by number, those of the project it does not reach.
    pub fn positions(&self, root: ItemNumber) -> BTreeMap<ItemNumber, usize> {
        let project = self.item(root).and_then(|item| item.project.as_deref());
        let of_project = |n: &ItemNumber| self.item(*n).is_some_and(|item| item.project.as_deref() == project);
        let mut positions = BTreeMap::new();
        let mut stack = vec![root];
        while let Some(at) = stack.pop() {
            if self.ended(at) || positions.contains_key(&at) || !of_project(&at) {
                continue;
            }
            positions.insert(at, positions.len());
            // The first sibling is visited first: pushed last.
            stack.extend(self.siblings(at).into_iter().rev());
        }
        let unreached: Vec<ItemNumber> = (self.index.unended.iter())
            .filter(|n| of_project(n) && !positions.contains_key(n))
            .copied()
            .collect();
        for n in unreached {
            positions.insert(n, positions.len());
        }
        positions
    }

    /// Why the item is on hold, where it is: put on hold itself, or every item of its project that depends on it and
    /// has not ended is on hold, the hold then coming from that of the first of them by number. An item nothing of its
    /// project that has not ended depends on, and one that has ended, is on hold only where it was put on hold itself.
    pub fn hold_of(&self, item: ItemNumber) -> Option<Hold> {
        if let Some(known) = self.holds.borrow().get(&item) {
            return known.clone();
        }
        let hold = self.find_hold(item);
        self.holds.borrow_mut().insert(item, hold.clone());
        hold
    }

    fn find_hold(&self, item: ItemNumber) -> Option<Hold> {
        let own = self.item(item).and_then(|it| it.hold.as_ref());
        if let Some(reason) = own {
            return Some(Hold {
                from: item,
                reason: reason.clone(),
            });
        }
        if self.ended(item) {
            return None;
        }
        let mut first = None;
        for dependent in self.dependents_within(item) {
            let hold = self.hold_of(dependent)?;
            first.get_or_insert(hold);
        }
        first
    }

    /// The items of this item's own project that depend on it and have not ended, in the order of their numbers.
    fn dependents_within(&self, item: ItemNumber) -> Vec<ItemNumber> {
        let project = self.item(item).map(|it| it.project.as_deref());
        (self.index.dependents.get(&item).into_iter().flatten())
            .filter(|n| !self.ended(**n) && self.item(**n).map(|it| it.project.as_deref()) == project)
            .copied()
            .collect()
    }

    /// Whether the item is in the running scope: it is open, or an item of its project that depends on it and has not
    /// ended is in the scope and not on hold.
    pub fn in_scope(&self, item: ItemNumber) -> bool {
        if let Some(known) = self.scoped.borrow().get(&item) {
            return *known;
        }
        let scoped = self.open.contains(&item)
            || (self.dependents_within(item).into_iter())
                .any(|dependent| self.in_scope(dependent) && self.hold_of(dependent).is_none());
        self.scoped.borrow_mut().insert(item, scoped);
        scoped
    }

    /// Where the item stands as to running: on hold before out of the running scope, since a hold says why.
    pub fn standing(&self, item: ItemNumber) -> ItemStanding {
        if let Some(hold) = self.hold_of(item) {
            return ItemStanding::OnHold(hold);
        }
        if self.in_scope(item) {
            ItemStanding::Running
        } else {
            ItemStanding::Out
        }
    }
}

#[cfg(test)]
#[path = "tests/standing.rs"]
mod tests;
