//! Where each item stands among the others: the order the free slots of its project go in, whether it is on hold, and
//! whether it is in the running scope. Each is a function of the items as they stand, of which of them have ended and of
//! which are open, and nothing else: the driver, the page's reads and the command line all read them here, so that no
//! copy of a rule is kept beside another.
//!
//! - The order of an item's dependencies is its own ([`Item::order`]): the order of its siblings among those it depends
//!   on. A project's order is a walk from its root down through each item's dependencies in their order, each item
//!   taking the place of the first time the walk reaches it: an item several items depend on takes the earliest of their
//!   places. An item that has ended stands in no order.
//! - An item is on hold where it was put on hold itself, or, not having ended, where every item that depends on it and
//!   has not ended is on hold: the hold comes from the item put on hold that the first of them, by number, has it from.
//! - An item is in the running scope where it is open, or an item that depends on it, directly or not, is.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::{Item, ItemNumber};

/// Where an item stands as to running: what the engine writes into its work, as the value of the datum whose source
/// holds back rounds (`running`), and the reason it gives with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemStanding {
    /// It is in the running scope and not on hold: its work goes on.
    Running,
    /// It is on hold: put on hold itself, or by every item that depends on it ([`Items::hold_of`]).
    OnHold(Hold),
    /// It is outside the running scope: no open item reaches it.
    Out,
}

/// Why an item is on hold: the item that was put on hold, itself or one that depends on it, and the reason given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hold {
    pub from: ItemNumber,
    pub reason: String,
}

/// The items, as they stand, read for where each stands among the others.
pub struct Items<'a> {
    items: BTreeMap<ItemNumber, &'a Item>,
    /// The items that depend on each item, in the order of their numbers.
    dependents: BTreeMap<ItemNumber, Vec<ItemNumber>>,
    ended: BTreeSet<ItemNumber>,
    /// The items open in the running scope.
    open: BTreeSet<ItemNumber>,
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
        let mut dependents: BTreeMap<ItemNumber, Vec<ItemNumber>> = BTreeMap::new();
        for item in items.values() {
            for on in &item.depends_on {
                dependents.entry(*on).or_default().push(item.number);
            }
        }
        Items {
            items,
            dependents,
            ended,
            open,
            holds: RefCell::new(BTreeMap::new()),
            scoped: RefCell::new(BTreeMap::new()),
        }
    }

    /// The item of this number, as it stands; none where the items hold no such item.
    pub fn item(&self, item: ItemNumber) -> Option<&'a Item> {
        self.items.get(&item).copied()
    }

    /// Whether the item has ended.
    pub fn ended(&self, item: ItemNumber) -> bool {
        self.ended.contains(&item)
    }

    /// The items this one depends on that have not ended, in its order of them.
    pub fn siblings(&self, parent: ItemNumber) -> Vec<ItemNumber> {
        let Some(item) = self.items.get(&parent) else {
            return Vec::new();
        };
        (item.order.iter()).filter(|on| !self.ended(**on)).copied().collect()
    }

    /// The place of each item of the root's project that has not ended, counting from zero: the walk from the root
    /// down through each item's dependencies of the same project in their order, each taking the place of the first
    /// time the walk reaches it, and after them, by number, those of the project it does not reach.
    pub fn positions(&self, root: ItemNumber) -> BTreeMap<ItemNumber, usize> {
        let project = self.items.get(&root).and_then(|item| item.project.as_deref());
        let of_project = |n: &ItemNumber| self.items.get(n).is_some_and(|item| item.project.as_deref() == project);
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
        let unreached: Vec<ItemNumber> = (self.items.keys())
            .filter(|n| of_project(n) && !self.ended(**n) && !positions.contains_key(n))
            .copied()
            .collect();
        for n in unreached {
            positions.insert(n, positions.len());
        }
        positions
    }

    /// Why the item is on hold, where it is: put on hold itself, or every item that depends on it and has not ended
    /// is on hold, the hold then coming from that of the first of them by number. An item nothing that has not ended
    /// depends on, and one that has ended, is on hold only where it was put on hold itself.
    pub fn hold_of(&self, item: ItemNumber) -> Option<Hold> {
        if let Some(known) = self.holds.borrow().get(&item) {
            return known.clone();
        }
        let hold = self.find_hold(item);
        self.holds.borrow_mut().insert(item, hold.clone());
        hold
    }

    fn find_hold(&self, item: ItemNumber) -> Option<Hold> {
        let own = self.items.get(&item).and_then(|it| it.hold.as_ref());
        if let Some(reason) = own {
            return Some(Hold {
                from: item,
                reason: reason.clone(),
            });
        }
        if self.ended(item) {
            return None;
        }
        let dependents: Vec<ItemNumber> = (self.dependents.get(&item).into_iter().flatten())
            .filter(|n| !self.ended(**n))
            .copied()
            .collect();
        let mut first = None;
        for dependent in dependents {
            let hold = self.hold_of(dependent)?;
            first.get_or_insert(hold);
        }
        first
    }

    /// Whether the item is in the running scope: it is open, or an item that depends on it, directly or not, is.
    pub fn in_scope(&self, item: ItemNumber) -> bool {
        if let Some(known) = self.scoped.borrow().get(&item) {
            return *known;
        }
        let scoped = self.open.contains(&item)
            || (self.dependents.get(&item).into_iter().flatten()).any(|dependent| self.in_scope(*dependent));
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
