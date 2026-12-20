//! The tree of a project's items, as the owner's Console draws it (`client/src/console/items.ts`, `shownTree`): each
//! item stands whole under its main dependent, the item whose dependency on it the store keeps as its main one, where
//! that item is of its own project; under each other item that depends on it, a pointer to it stands. An item whose
//! main dependent is of another project, or that no item depends on, stands at the top of its project's tree. An item
//! that ended is drawn only where an item not ended stands under it; the others are counted on the line of the item
//! they stand under. The tool `look` writes this tree, and the page is to read it from here, so that both read one
//! tree.

use std::collections::{BTreeMap, BTreeSet};

use decide::{Decision, End};
use driver::Driver;

/// How an item stands, as the tree tells items apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Its work has not ended.
    Open,
    /// Its work merged, by the engine or outside it.
    Merged,
    /// Its work completed without a merge.
    Completed,
    /// Its item was cancelled.
    Cancelled,
}

/// What the tree reads of an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub item: u64,
    /// The project it belongs to; none for an item added before items had projects.
    pub project: Option<String>,
    /// The items it depends on, as the store keeps them.
    pub depends_on: Vec<u64>,
    /// The same items, in its order of them, the first to be done first ([`store::Item::order`]).
    pub order: Vec<u64>,
    /// The item whose dependency on it is its main one; none where no item depends on it.
    pub main_dependent: Option<u64>,
    pub standing: Standing,
}

/// An item as the tree draws it: whole, with the items under it, or as a pointer to where it is drawn whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub item: u64,
    /// Whether it is a pointer to the item, which is drawn whole elsewhere.
    pub pointer: bool,
    /// The items it depends on that are drawn under it: those it is the main dependent of, whole, and a pointer to each
    /// other one, together in its order of what it depends on (decision
    /// the-order-is-each-items-order-of-what-it-depends-on). A pointer has none.
    pub children: Vec<Node>,
    /// The items it is the main dependent of that merged, and are not drawn, as nothing not ended stands under them.
    pub merged: Vec<u64>,
    pub completed: Vec<u64>,
    /// The same, of those that were cancelled.
    pub cancelled: Vec<u64>,
}

impl Node {
    /// How many items are drawn under it, at every depth, pointers among them.
    pub fn under(&self) -> usize {
        self.children.iter().map(|child| 1 + child.under()).sum()
    }
}

/// Every item the driver holds, as the tree reads it.
pub fn listed(driver: &Driver) -> Vec<Listed> {
    (driver.works())
        .map(|kept| Listed {
            item: kept.item.number.0,
            project: kept.item.project.clone(),
            depends_on: kept.item.depends_on.iter().map(|on| on.0).collect(),
            order: kept.item.order.iter().map(|on| on.0).collect(),
            main_dependent: driver.main_dependent(kept.item.number).map(|main| main.0),
            standing: match kept.decision() {
                Decision::Ended(End::Merged | End::MergedOutside) => Standing::Merged,
                Decision::Ended(End::Completed) => Standing::Completed,
                Decision::Ended(End::Cancelled) => Standing::Cancelled,
                _ => Standing::Open,
            },
        })
        .collect()
}

/// The items of `items`, as the tree reads them, worked out once for each tree drawn of them.
struct Trees<'a> {
    by: BTreeMap<u64, &'a Listed>,
    /// The items each item is the main dependent of, of its own project.
    under: BTreeMap<u64, Vec<u64>>,
    /// The other items each item depends on.
    besides: BTreeMap<u64, Vec<u64>>,
    /// The items that stand under their main dependent.
    above: BTreeSet<u64>,
    /// Whether each item is drawn, as [`Trees::keep`] found it.
    kept: BTreeMap<u64, bool>,
}

impl<'a> Trees<'a> {
    fn of(items: &'a [Listed]) -> Trees<'a> {
        let by: BTreeMap<u64, &Listed> = items.iter().map(|listed| (listed.item, listed)).collect();
        // Each item's main dependent, where that item is of its own project.
        let main: BTreeMap<u64, u64> = (items.iter())
            .filter_map(|listed| {
                let dependent = by.get(&listed.main_dependent?)?;
                (dependent.project == listed.project).then_some((listed.item, dependent.item))
            })
            .collect();
        let mut trees = Trees {
            by,
            under: BTreeMap::new(),
            besides: BTreeMap::new(),
            above: BTreeSet::new(),
            kept: BTreeMap::new(),
        };
        for listed in items {
            let mut seen = BTreeSet::new();
            for on in &listed.depends_on {
                if !trees.by.contains_key(on) || *on == listed.item || !seen.insert(*on) {
                    continue;
                }
                if main.get(on) == Some(&listed.item) {
                    trees.under.entry(listed.item).or_default().push(*on);
                    trees.above.insert(*on);
                } else {
                    trees.besides.entry(listed.item).or_default().push(*on);
                }
            }
        }
        trees
    }

    /// Whether the item is drawn: it has not ended, or an item drawn stands under it. An item met again on its own way
    /// down, which only a cycle of dependencies does, is taken as it stands itself.
    fn keep(&mut self, item: u64) -> bool {
        if let Some(known) = self.kept.get(&item) {
            return *known;
        }
        let own = self
            .by
            .get(&item)
            .is_some_and(|listed| listed.standing == Standing::Open);
        self.kept.insert(item, own);
        // default: an item no item stands under has none.
        let under = self.under.get(&item).cloned().unwrap_or_default();
        let mut any = false;
        for child in under {
            any |= self.keep(child);
        }
        let kept = own || any;
        self.kept.insert(item, kept);
        kept
    }

    /// The item drawn whole, with what stands under it. `making` holds the items on its way down, which a cycle of
    /// dependencies would meet again: such an item is not gone down again.
    fn make(&mut self, item: u64, making: &mut BTreeSet<u64>) -> Node {
        making.insert(item);
        // default: an item no item stands under has none.
        let mut under = self.under.get(&item).cloned().unwrap_or_default();
        under.sort_unstable();
        let (mut children, mut merged, mut completed, mut cancelled) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for child in under {
            if making.contains(&child) {
                continue;
            }
            if self.keep(child) {
                children.push(self.make(child, making));
                continue;
            }
            match self.by.get(&child).map(|listed| listed.standing) {
                Some(Standing::Merged) => merged.push(child),
                Some(Standing::Completed) => completed.push(child),
                Some(Standing::Cancelled) => cancelled.push(child),
                Some(Standing::Open) | None => {}
            }
        }
        // default: an item that depends on no other item but those it stands over has none beside.
        let mut besides = self.besides.get(&item).cloned().unwrap_or_default();
        besides.sort_unstable();
        for other in besides {
            if self.keep(other) {
                children.push(Node {
                    item: other,
                    pointer: true,
                    children: Vec::new(),
                    merged: Vec::new(),
                    completed: Vec::new(),
                    cancelled: Vec::new(),
                });
            }
        }
        making.remove(&item);
        // The items drawn under it and the pointers stand together in its order.
        if let Some(listed) = self.by.get(&item) {
            // default: an item its order does not hold stands after those it holds, by number.
            let place = |on: u64| listed.order.iter().position(|o| *o == on).unwrap_or(usize::MAX);
            children.sort_by_key(|node| (place(node.item), node.item));
        }
        Node {
            item,
            pointer: false,
            children,
            merged,
            completed,
            cancelled,
        }
    }
}

/// The tree of the project's items: each item that stands at the top of it, in the order of their numbers, with what
/// stands under it. Of the items of no project where `project` is none.
pub fn tops(items: &[Listed], project: Option<&str>) -> Vec<Node> {
    let mut trees = Trees::of(items);
    let mut tops: Vec<u64> = (items.iter())
        .filter(|listed| listed.project.as_deref() == project && !trees.above.contains(&listed.item))
        .map(|listed| listed.item)
        .collect();
    tops.sort_unstable();
    let mut drawn = Vec::new();
    for top in tops {
        if trees.keep(top) {
            drawn.push(trees.make(top, &mut BTreeSet::new()));
        }
    }
    drawn
}

/// The tree under the item: the item drawn whole, whether or not it ended, with what stands under it; none where there
/// is no such item.
pub fn under(items: &[Listed], item: u64) -> Option<Node> {
    let mut trees = Trees::of(items);
    trees
        .by
        .contains_key(&item)
        .then(|| trees.make(item, &mut BTreeSet::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(item: u64, project: &str, depends_on: &[u64], main: Option<u64>, standing: Standing) -> Listed {
        Listed {
            item,
            project: Some(project.to_string()),
            depends_on: depends_on.to_vec(),
            order: depends_on.to_vec(),
            main_dependent: main,
            standing,
        }
    }

    /// The tree as lines: each item indented by its depth, a pointer marked `>`, and what ended under it counted.
    fn drawn(nodes: &[Node], depth: usize, out: &mut Vec<String>) {
        for node in nodes {
            let mark = if node.pointer { ">" } else { "" };
            let ended = match (node.merged.len(), node.cancelled.len()) {
                (0, 0) => String::new(),
                (m, c) => format!(" ({m} merged, {c} cancelled)"),
            };
            out.push(format!("{}{mark}{}{ended}", "  ".repeat(depth), node.item));
            drawn(&node.children, depth + 1, out);
        }
    }

    fn lines(nodes: &[Node]) -> Vec<String> {
        let mut out = Vec::new();
        drawn(nodes, 0, &mut out);
        out
    }

    // Two items wait for #3, whose main dependent is #1: #3 is drawn whole once, under #1, and pointed to under #2;
    // #4 of another project, which #2 depends on, is pointed to and drawn in its own project's tree; and the items that
    // ended under #1 are counted on its line, but for #6, which ended with an item not ended under it. Fails where an
    // item several wait for is drawn whole twice, is drawn nowhere whole, or where an ended item is drawn that has
    // nothing open under it, as the Console's tree does not draw it.
    #[test]
    fn an_item_several_wait_for_is_drawn_whole_once_under_its_main_dependent_and_pointed_to_elsewhere() {
        let items = [
            item(1, "p", &[3, 5, 6, 8], None, Standing::Open),
            item(2, "p", &[3, 4], None, Standing::Open),
            item(3, "p", &[], Some(1), Standing::Open),
            item(4, "q", &[], Some(2), Standing::Open),
            item(5, "p", &[], Some(1), Standing::Merged),
            item(6, "p", &[7], Some(1), Standing::Cancelled),
            item(7, "p", &[], Some(6), Standing::Open),
            item(8, "p", &[], Some(1), Standing::Cancelled),
        ];
        assert_eq!(
            lines(&tops(&items, Some("p"))),
            ["1 (1 merged, 1 cancelled)", "  3", "  6", "    7", "2", "  >3", "  >4"]
        );
        assert_eq!(
            lines(&tops(&items, Some("q"))),
            ["4"],
            "another project's item stands at the top of its own"
        );
        assert_eq!(lines(&[under(&items, 6).expect("the item")]), ["6", "  7"]);
        assert_eq!(under(&items, 9), None);
    }

    // Reference: decision the-order-is-each-items-order-of-what-it-depends-on. The items drawn whole under an item and
    // the pointers beside them stand together in the item's order, the first to be done first, as the Console's tree
    // stands them. Fails where they stand by number, or the pointers after the items drawn whole.
    #[test]
    fn the_items_under_an_item_and_the_pointers_beside_them_stand_together_in_its_order() {
        let mut first = item(1, "p", &[2, 3, 4], None, Standing::Open);
        first.order = vec![4, 2, 3];
        let items = [
            first,
            item(2, "p", &[], Some(1), Standing::Open),
            item(3, "p", &[], Some(5), Standing::Open),
            item(4, "p", &[], Some(1), Standing::Open),
            item(5, "p", &[3], None, Standing::Open),
        ];
        assert_eq!(lines(&tops(&items, Some("p"))), ["1", "  4", "  2", "  >3", "5", "  3"]);
    }

    // A cycle of dependencies, which no item should be in, is drawn without going round it again, and a project whose
    // items have all ended has no tree. Fails where the walk goes round the cycle forever.
    #[test]
    fn a_cycle_is_not_gone_round_again_and_a_project_whose_items_all_ended_has_no_tree() {
        let items = [
            item(1, "p", &[2], Some(2), Standing::Open),
            item(2, "p", &[1], Some(1), Standing::Open),
        ];
        assert_eq!(lines(&[under(&items, 1).expect("the item")]), ["1", "  2"]);
        let ended = [item(1, "p", &[], None, Standing::Merged)];
        assert!(tops(&ended, Some("p")).is_empty());
    }
}
