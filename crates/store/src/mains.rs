//! The main dependency of each item: of the dependencies on an item, the one whose item the owner's page draws it
//! whole under, a shadow of it standing under the item of each other (decisions `an-item-stands-in-one-place` and
//! `which-dependent-is-main`). An item that some item depends on has exactly one, at all times, and an item nothing
//! depends on has none. The store keeps that itself, in every write that can change what depends on what or which
//! items are cancelled, so that no caller can break it. No change takes the mark off a dependency; it only moves to
//! another.
//!
//! The dependencies on an item are put in an order by two rules, which come in one order or the other by whether the
//! item is cancelled. Of an item not cancelled, one of an item not cancelled comes before one of a cancelled item, and
//! then one of an item of the item's own project before one of another, as the page draws each project's tree apart.
//! Of a cancelled item, one of an item of its own project comes first, and then one of an item not cancelled. A
//! cancelled item may so stand under a cancelled item of its own project, and an item not cancelled never stands
//! under a cancelled one while an item not cancelled depends on it.
//!
//! - The first dependency on an item is its main one.
//! - A dependency chosen as the main one ([`ItemChange::Main`](crate::ItemChange::Main)) takes the place of the one
//!   before it.
//! - The main one goes when its dependency is taken away, or when it fails the first of the two rules and another
//!   meets it: of an item not cancelled, when the main one is of a cancelled item and an item not cancelled depends on
//!   the item; of a cancelled item, when the main one is of an item of another project and an item of its own project
//!   depends on it. It goes too where it goes round, as below, unless the write chose it. One of those left is then
//!   chosen. A cancel takes no dependency away, so a cancel or a reopen, of the item or of an item that depends on it,
//!   moves the main one only by these rules.
//!
//! Where one is chosen, it is of the dependencies on the item one that goes round no other ([`detours`]), then the
//! first by the two rules, then the earliest made, then that of the item of the lowest number ([`settled`]).
//!
//! A main dependency goes round where the item it is of reaches the item depended on through another item that depends
//! on it too and is of the same project: the item would stand beside the one it waits for, under the same item. The
//! way is made of items not cancelled: a cancelled item waits for nothing and nothing waits for it, so it is no step of
//! a way and no item to stand beside, and an item that reaches the item depended on only through one goes round none.
//! A cancel so takes an item from under the cancelled item that another item reached it through, and a reopen takes
//! it back, by the rules above. Some dependent of an item never goes round, as there is no cycle, so the choice always
//! has one to take; and of the dependents of the item's own project one never goes round, so a cancelled item that an
//! item of its own project depends on is always given one of its own project. A main dependency that goes round is not
//! kept by a write, other than one the write chose: the driver refuses an act that chooses one that goes round, and
//! the store keeps what the write chooses, so a main dependency that went round before the rule, or that a cancel, a
//! reopen or a dependency made go round, is moved by the next write.
//!
//! The store keeps a row each time the main dependency of an item changes (`mains`), so that its rows are only added
//! to: the latest row of an item names its main dependency, or none once nothing depends on it.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, params};
use work::Time;

use crate::{Fault, Item, ItemNumber, cached, execute, items};

/// The main dependency of each item that some item depends on: by that item, the item whose dependency on it is the
/// main one.
pub type Mains = BTreeMap<ItemNumber, ItemNumber>;

/// A main dependency that goes round: the main dependency of `of` is that of `main`, which reaches `of` through
/// `through`, another item of `of`'s project that depends on `of`. `of` is to stand under `through`, the one of those
/// `main` reaches that reaches no other.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Detour {
    pub of: ItemNumber,
    pub main: ItemNumber,
    pub through: ItemNumber,
}

/// What each item reaches through what it depends on, worked out once for each item asked, by way of items not
/// cancelled alone.
struct Reach<'a> {
    depends_on: BTreeMap<ItemNumber, &'a [ItemNumber]>,
    cancelled: &'a BTreeSet<ItemNumber>,
    reached: BTreeMap<ItemNumber, BTreeSet<ItemNumber>>,
}

impl<'a> Reach<'a> {
    fn new(items: &'a [Item], cancelled: &'a BTreeSet<ItemNumber>) -> Self {
        Reach {
            depends_on: items
                .iter()
                .map(|item| (item.number, item.depends_on.as_slice()))
                .collect(),
            cancelled,
            reached: BTreeMap::new(),
        }
    }

    /// The items not cancelled `item` depends on, and those they depend on, and so on; not `item`, there being no
    /// cycle. A cancelled item is no step of a way, so it is not reached, and a cancelled `item` reaches none.
    fn from(&mut self, item: ItemNumber) -> &BTreeSet<ItemNumber> {
        if !self.reached.contains_key(&item) {
            let mut seen = BTreeSet::new();
            if !self.cancelled.contains(&item) {
                let mut left = vec![item];
                while let Some(next) = left.pop() {
                    // default: an item that depends on none is an empty list of the items it depends on.
                    for on in self.depends_on.get(&next).copied().unwrap_or_default() {
                        if !self.cancelled.contains(on) && seen.insert(*on) {
                            left.push(*on);
                        }
                    }
                }
            }
            self.reached.insert(item, seen);
        }
        &self.reached[&item]
    }

    /// Where `main`, a dependent of an item whose dependents of its own project are `siblings`, reaches the item through
    /// one of them: the lowest-numbered of those it reaches that reaches no other. None where it reaches none, and for
    /// a dependent of another project, which stands in another tree.
    fn round(&mut self, main: ItemNumber, siblings: &[ItemNumber]) -> Option<ItemNumber> {
        if siblings.len() < 2 || !siblings.contains(&main) {
            return None;
        }
        let reached: Vec<ItemNumber> = (siblings.iter().copied())
            .filter(|other| *other != main && self.from(main).contains(other))
            .collect();
        reached
            .into_iter()
            .find(|other| !siblings.iter().any(|third| self.from(*other).contains(third)))
    }
}

/// Of the items that depend on `of`, those of the project `of` is of: the items that stand beside one another under the
/// item `of` stands under.
fn siblings(
    of: ItemNumber,
    by: impl Iterator<Item = ItemNumber>,
    project: &BTreeMap<ItemNumber, Option<&str>>,
) -> Vec<ItemNumber> {
    by.filter(|dependent| project.get(dependent) == project.get(&of))
        .collect()
}

/// Each main dependency of `mains`, of an item, that goes round, in the order of the items, by way of the items not in
/// `cancelled` alone. Of the dependencies a main dependency is of, one of an item that does not depend on it, or of
/// another project than the item's, goes round none.
pub fn detours(items: &[Item], cancelled: &BTreeSet<ItemNumber>, mains: &Mains) -> Vec<Detour> {
    let project: BTreeMap<ItemNumber, Option<&str>> = (items.iter())
        .map(|item| (item.number, item.project.as_deref()))
        .collect();
    let mut by: BTreeMap<ItemNumber, Vec<ItemNumber>> = BTreeMap::new();
    for item in items {
        for on in &item.depends_on {
            by.entry(*on).or_default().push(item.number);
        }
    }
    let mut reach = Reach::new(items, cancelled);
    (mains.iter())
        .filter_map(|(of, main)| {
            let siblings = siblings(*of, by.get(of)?.iter().copied(), &project);
            let through = reach.round(*main, &siblings)?;
            Some(Detour {
                of: *of,
                main: *main,
                through,
            })
        })
        .collect()
}

/// The main dependencies as a write leaves them. `kept` holds them as they stood before the write, with each one the
/// write chose set over them in turn, and `asked` those the write chose, each as the item depended on and the item
/// whose dependency on it is the main one; `items`, and `cancelled`, the items whose works are cancelled, are as the
/// write leaves them. A main dependency stays while it is there, while it meets the first of the two rules of the order
/// the module says or no dependency on the same item does, and while it goes round no other or the write chose it;
/// otherwise one is chosen, as the module says. A caller that would know what a write will leave before it is made,
/// such as the driver holding an act to how many children it leaves an item with, gives it the items, the cancels and
/// the main dependencies chosen as the write would leave them.
pub fn settled(
    items: &[Item],
    cancelled: &BTreeSet<ItemNumber>,
    kept: &Mains,
    asked: &[(ItemNumber, ItemNumber)],
) -> Mains {
    let project: BTreeMap<ItemNumber, Option<&str>> = (items.iter())
        .map(|item| (item.number, item.project.as_deref()))
        .collect();
    // Each dependency on an item, by that item: the item that depends on it, and when it was made.
    let mut on: BTreeMap<ItemNumber, Vec<(ItemNumber, Time)>> = BTreeMap::new();
    for item in items {
        for (of, made) in item.dependencies_made() {
            on.entry(of).or_default().push((item.number, made));
        }
    }
    let is_cancelled = |item: &ItemNumber| cancelled.contains(item);
    let mut reach = Reach::new(items, cancelled);
    (on.into_iter())
        .filter_map(|(of, by)| {
            // Where the dependency of `dependent` on `of` stands by the two rules, each false where it is met: of a
            // cancelled item, being of an item of another project, then of a cancelled item; of any other, the two
            // the other way round.
            let order = |dependent: &ItemNumber| {
                let other_project = project.get(dependent) != project.get(&of);
                match is_cancelled(&of) {
                    true => (other_project, is_cancelled(dependent)),
                    false => (is_cancelled(dependent), other_project),
                }
            };
            let none_meets_the_first = by.iter().all(|(dependent, _)| order(dependent).0);
            let siblings = siblings(of, by.iter().map(|(dependent, _)| *dependent), &project);
            let stays = (kept.get(&of)).filter(|main| {
                by.iter().any(|(dependent, _)| dependent == *main)
                    && (none_meets_the_first || !order(main).0)
                    && (asked.contains(&(of, **main)) || reach.round(**main, &siblings).is_none())
            });
            let take = || {
                (by.iter())
                    .filter(|(dependent, _)| reach.round(*dependent, &siblings).is_none())
                    .min_by_key(|(dependent, made)| (order(dependent), *made, *dependent))
                    .map(|(dependent, _)| *dependent)
            };
            Some((of, stays.copied().or_else(take)?))
        })
        .collect()
}

/// The main dependency of each item some item depends on, as the store keeps them. Refused where what it keeps
/// breaks the rule: an item depended on with none, or with the dependency of an item that does not depend on it, or
/// an item nothing depends on with one.
pub(crate) fn mains(db: &Connection) -> Result<Mains, Fault> {
    let kept = kept(db)?;
    let mut depended: BTreeMap<ItemNumber, BTreeSet<ItemNumber>> = BTreeMap::new();
    for item in items::items(db)? {
        for on in &item.depends_on {
            depended.entry(*on).or_default().insert(item.number);
        }
    }
    for (of, by) in &depended {
        match kept.get(of) {
            Some(main) if by.contains(main) => {}
            Some(main) => {
                return Err(broken(format!(
                    "the main dependency of {of} is that of {main}, which does not depend on it"
                )));
            }
            None => return Err(broken(format!("{of} is depended on, and has no main dependency"))),
        }
    }
    if let Some(of) = kept.keys().find(|of| !depended.contains_key(*of)) {
        return Err(broken(format!("nothing depends on {of}, and it has a main dependency")));
    }
    Ok(kept)
}

/// Keeps the main dependencies as a write leaves them, at its time, none for a write that kept no time: each one the
/// write chose (`chosen`, of an item by the item that depends on it), in the order chosen, set over those kept before
/// it, and the rest as [`settled`] makes them. A row is kept for each item whose main dependency changed, and one that
/// names none for each item nothing depends on any more.
pub(crate) fn settle(db: &Connection, at: Option<Time>, chosen: &[(ItemNumber, ItemNumber)]) -> Result<(), Fault> {
    settle_over(db, &items::items(db)?, at, chosen)
}

/// [`settle`], over these items, as the store reads them.
fn settle_over(
    db: &Connection,
    items: &[Item],
    at: Option<Time>,
    chosen: &[(ItemNumber, ItemNumber)],
) -> Result<(), Fault> {
    let before = kept(db)?;
    let mut wanted = before.clone();
    wanted.extend(chosen.iter().copied());
    let after = settled(items, &cancelled(db)?, &wanted, chosen);
    for (of, main) in &after {
        if before.get(of) != Some(main) {
            keep(db, *of, Some(*main), at)?;
        }
    }
    for of in before.keys().filter(|of| !after.contains_key(*of)) {
        keep(db, *of, None, at)?;
    }
    Ok(())
}

/// Marks the main dependency of each item some item depends on, as the store first keeps them: each chosen as the
/// module says, none being kept before, with no time.
pub(crate) fn mark(db: &Connection) -> Result<(), Fault> {
    // The step runs as its migration does, before the migration that keeps who made each change of an item.
    settle_over(db, &items::items_before_makers_were_kept(db)?, None, &[])
}

/// The main dependencies the store keeps: of each item, the one its latest row names, where that names one.
fn kept(db: &Connection) -> Result<Mains, Fault> {
    let mut query = cached(
        db,
        "SELECT on_item, item FROM mains AS latest \
         WHERE n = (SELECT max(n) FROM mains WHERE on_item = latest.on_item)",
    )?;
    let rows = query.query_map([], |row| Ok((row.get::<_, u64>(0)?, row.get::<_, Option<u64>>(1)?)))?;
    let mut kept = Mains::new();
    for row in rows {
        if let (of, Some(main)) = row? {
            kept.insert(ItemNumber(of), ItemNumber(main));
        }
    }
    Ok(kept)
}

/// The items whose works are cancelled: cancelled, and not reopened since.
fn cancelled(db: &Connection) -> Result<BTreeSet<ItemNumber>, Fault> {
    let mut query = cached(
        db,
        "SELECT works.item FROM works \
         WHERE (SELECT max(at) FROM cancelled WHERE work = works.number) \
             > coalesce((SELECT max(at) FROM reopened WHERE work = works.number), -1)",
    )?;
    let rows = query.query_map([], |row| row.get::<_, u64>(0))?;
    let mut cancelled = BTreeSet::new();
    for row in rows {
        cancelled.insert(ItemNumber(row?));
    }
    Ok(cancelled)
}

/// Keeps that the main dependency of `of` is that of `main` from this time on, or that it has none.
fn keep(db: &Connection, of: ItemNumber, main: Option<ItemNumber>, at: Option<Time>) -> Result<(), Fault> {
    execute(
        db,
        "INSERT INTO mains (on_item, item, at) VALUES (?1, ?2, ?3)",
        params![of.0, main.map(|main| main.0), at.map(|at| at.0)],
    )?;
    Ok(())
}

/// A fault of what the store keeps of the main dependencies.
fn broken(message: String) -> Fault {
    Fault::Value {
        table: "mains",
        message,
    }
}
