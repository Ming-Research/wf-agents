//! The items, the things to be done, and the works done for them.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use work::remark::Awaits;
use work::{Actor, Time};

use crate::{Fault, cached, execute};

/// The longest a tag may be, in characters.
pub const TAG_CHARS: usize = 40;

/// Whether the tag is no name an item or an observation may carry: it is empty, longer than [`TAG_CHARS`], or holds a
/// space or a comma.
pub fn tag_is_bad(tag: &str) -> bool {
    tag.is_empty() || tag.chars().count() > TAG_CHARS || tag.chars().any(|c| c.is_whitespace() || c == ',')
}

/// The number of an item, given by the store, counting from one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ItemNumber(pub u64);

/// The number of a work, given by the store, counting from one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkNumber(pub u64);

/// An item's number as it is written wherever the engine writes one in words: `#79`. A number in an address, a branch's
/// or a session's name, an argument of the command line or the line of a commit that names its item (`Item: 79`) is the
/// bare number.
impl std::fmt::Display for ItemNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// What a remark awaits, as it is written in an act, kept by the store and shown: the words [`Awaits::read`] reads.
pub fn awaits_words(awaits: &Awaits) -> String {
    match awaits {
        Awaits::Overseer => "overseer".to_string(),
        Awaits::Project(project) => project.clone(),
        Awaits::Item(number) => ItemNumber(*number).to_string(),
    }
}

impl ItemNumber {
    /// The item a number written as [`Display`](std::fmt::Display) writes it, `#79`, numbers; none for any other text.
    pub fn from_written(text: &str) -> Option<ItemNumber> {
        let digits = text.strip_prefix('#')?;
        // A sign is no part of a number, which `parse` would take.
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // default: it returns none for text that is not an item's number, and its callers decide what to do with none.
        digits.parse().ok().map(ItemNumber)
    }
}

/// A work's number as it is written wherever the engine writes one in words: `W43`.
impl std::fmt::Display for WorkNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "W{}", self.0)
    }
}

impl WorkNumber {
    /// The work a number written as [`Display`](std::fmt::Display) writes it, `W43`, numbers; none for any other text.
    pub fn from_written(text: &str) -> Option<WorkNumber> {
        let digits = text.strip_prefix('W')?;
        // A sign is no part of a number, which `parse` would take.
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // default: it returns none for text that is not a work number, and its callers decide what to do with none.
        digits.parse().ok().map(WorkNumber)
    }
}

/// What an item continues: an existing branch of its project's repository, or a pull request on its host, from whose
/// head its work starts instead of from the head of main.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Continues {
    /// The branch of this name.
    Branch(String),
    /// The pull request of this number on the host.
    Pull(u64),
}

impl Continues {
    /// The words the store keeps it in: `branch:<name>` or `pull:<number>`.
    pub fn kept(&self) -> String {
        match self {
            Continues::Branch(name) => format!("branch:{name}"),
            Continues::Pull(number) => format!("pull:{number}"),
        }
    }

    /// What [`Continues::kept`] kept; none for words it did not make.
    pub fn from_kept(text: &str) -> Option<Continues> {
        if let Some(name) = text.strip_prefix("branch:") {
            return Some(Continues::Branch(name.to_string()));
        }
        // default: it returns none for words it did not make, and `items_of` turns that into a Fault.
        text.strip_prefix("pull:")?.parse().ok().map(Continues::Pull)
    }

    /// What it names, as a sentence says it: `the branch <name>` or `pull request <number>`.
    pub fn said(&self) -> String {
        match self {
            Continues::Branch(name) => format!("the branch {name}"),
            Continues::Pull(number) => format!("pull request {number}"),
        }
    }
}

/// The account an item is pinned to: its name, and the agents' program it was added for, which the rounds of the item's
/// work run with. The driver keeps the program as the item is pinned, so that what runs the work reads it of the item
/// alone; an account pinned to is not removed while the item's work has not ended, so it is the account's program.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub account: String,
    pub program: String,
}

/// A thing to be done, as it stands: what it was added as, with each change made to it since, in turn. What it stands
/// as is worked out of those by [`Item::new`] and [`Item::changed`] alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub number: ItemNumber,
    /// Its title: the latest it was given, or the one it was added with.
    pub title: String,
    /// The name of its level among the installation's levels: the latest it was put at, or the one it was added at;
    /// none for an item kept before items had levels and never put at one.
    pub level: Option<String>,
    /// The name of the project it belongs to, as the installation's settings name it, which it keeps; none for an item
    /// kept before items had projects.
    pub project: Option<String>,
    /// When it was added.
    pub added: Time,
    /// The items it depends on, in the order of their numbers: those it was added depending on, with each it came to
    /// depend on since, but those it no longer depends on.
    pub depends_on: Vec<ItemNumber>,
    /// The same items as [`Item::depends_on`], in their order: those it was added depending on in the order of their
    /// numbers, each it came to depend on since after them, and each moved where an [`ItemChange::Order`] put it. The
    /// first of them is the first to be done.
    pub order: Vec<ItemNumber>,
    /// Why it is on hold, where it is: the latest [`ItemChange::Hold`] made to it. An item only items on hold of its
    /// project depend on is on hold with them, which this does not say (`standing::hold_of`).
    pub hold: Option<String>,
    /// The tags it carries, in the order of their names: those it was added with, with each it came to carry since,
    /// but those it no longer carries.
    pub tags: Vec<String>,
    /// What it continues: the latest it was given, or the one it was added with; none where it continues nothing and
    /// its work starts from the head of main.
    pub continues: Option<Continues>,
    /// The account every round, keep-warm ping and fork of its work runs under: the latest it was pinned to; none where
    /// it is pinned to none, and its work runs under the account in use.
    pub account: Option<Pin>,
    /// Whether its work stops before the check that precedes the merge, until the owner lets it merge.
    pub holds_before_merge: bool,
    /// Whether its work goes first in its project's queue to check and merge.
    pub queue_first: bool,
    /// The occurrence of a failure of main this item repairs, if it was linked to one.
    pub repairs_main: Option<String>,
    /// What it was as it was added.
    pub first: First,
    /// Each change made to it since it was added, in the order they were made, read by [`Item::changes()`]. Only
    /// [`Item::changed`] adds to it, so that the order of their times is kept with it.
    changes: Vec<Change>,
    /// The position of each of its changes in [`Item::changes()`], in the order of their times and then of their
    /// positions ([`Item::changes_by_time`]).
    by_time: Vec<usize>,
    /// The positions of the changes that set or cleared the pin, ordered by time. A later record with an earlier
    /// time supersedes subsequent times, just as it supersedes them in a lookup by record order.
    pins: Vec<(Time, usize)>,
    /// Each time it was put first in the queue or taken back, with which of the two, ordered by time, a later record
    /// with an earlier time superseding as with the pins.
    queue_marks: Vec<(Time, bool)>,
}

#[cfg(test)]
thread_local! {
    static PIN_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// An item as it was added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct First {
    pub title: String,
    /// None for an item kept before items had levels.
    pub level: Option<String>,
    /// None for an item kept before items had projects.
    pub project: Option<String>,
    /// Each added before it, in the order of their numbers.
    pub depends_on: Vec<ItemNumber>,
    /// In the order of their names; none for an item kept before items carried tags.
    pub tags: Vec<String>,
    /// None for an item that continues nothing, and for one kept before items could continue anything.
    pub continues: Option<Continues>,
}

/// The items that come to depend on an item as it is added, with the change that makes them so: `why` is the reason for
/// it and `by` who made it, each none where it is not known.
#[derive(Clone, Copy, Debug, Default)]
pub struct Dependents<'a> {
    pub items: &'a [ItemNumber],
    pub why: Option<&'a str>,
    pub by: Option<&'a Actor>,
}

/// A change made to an item, at this time, and why, as whoever made it said; none for a change kept before changes
/// said why. `by` is who made it; none for a change kept before who made it was kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub at: Time,
    pub what: ItemChange,
    pub why: Option<String>,
    pub by: Option<Actor>,
}

/// What a change of an item does to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemChange {
    /// It is given this title.
    Title(String),
    /// It is put at this level, by the name of a level of the installation.
    Level(String),
    /// It comes to depend on this item.
    DependsOn(ItemNumber),
    /// It no longer depends on this item.
    NoLongerDependsOn(ItemNumber),
    /// Its dependency on this item becomes that item's main one, in place of the one that was: the one the owner's
    /// page draws that item whole under, which the store keeps ([`crate::Mains`]). It changes nothing of the item
    /// itself.
    Main(ItemNumber),
    /// It comes to carry this tag.
    Tagged(String),
    /// It no longer carries this tag.
    Untagged(String),
    /// It comes to continue this, or, with none, to continue nothing.
    Continues(Option<Continues>),
    /// Its work's rounds come to run under this account, or, with none, under the account in use.
    Account(Option<Pin>),
    /// Its work comes to stop, or comes no more to stop, before the check that precedes the merge, until the owner lets
    /// it merge.
    HoldsBeforeMerge(bool),
    /// Its work comes to go first, or comes to go no more first, in its project's queue to check and merge: ahead of
    /// every work that waits for the turn without this.
    QueueFirst(bool),
    /// Links the item to a failure of main, or clears its link.
    RepairsMain(Option<String>),
    /// It is put on hold for this reason, or, with none, taken off hold: on hold, its work begins nothing new that is
    /// not to finish a check and merge under way, and an item that only items on hold of its project depend on is on hold
    /// with it.
    Hold(Option<String>),
    /// Of the items it depends on, this one moves to this place: the order of what an item depends on is the order in
    /// which free slots go to their works.
    Order { item: ItemNumber, to: Place },
}

/// Where an item is moved to among the items its parent depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// Before all the others.
    First,
    /// After all the others.
    Last,
    /// Just before this one.
    Before(ItemNumber),
}

impl Item {
    /// The item as it stands once these changes are made, in turn, to what it was added as.
    pub fn new(number: ItemNumber, added: Time, first: First, changes: Vec<Change>) -> Item {
        let mut item = Item {
            number,
            title: first.title.clone(),
            level: first.level.clone(),
            project: first.project.clone(),
            added,
            depends_on: first.depends_on.clone(),
            order: first.depends_on.clone(),
            hold: None,
            tags: first.tags.clone(),
            continues: first.continues.clone(),
            account: None,
            holds_before_merge: false,
            queue_first: false,
            repairs_main: None,
            first,
            changes: Vec::new(),
            by_time: Vec::new(),
            pins: Vec::new(),
            queue_marks: Vec::new(),
        };
        for change in changes {
            item.changed(change);
        }
        item
    }

    /// Makes this change to the item, after those made before it. Its position is put among the others' in the order
    /// of their times by halving: at the end where the clock went on, as it does, and where it went back, after the
    /// positions of the changes made at or before its time.
    pub fn changed(&mut self, change: Change) {
        self.is(&change.what);
        let at = change.at;
        let i = (self.by_time).partition_point(|&j| self.changes[j].at <= at);
        self.by_time.insert(i, self.changes.len());
        if matches!(change.what, ItemChange::Account(_)) {
            let i = self.pins.partition_point(|&(time, _)| time < at);
            self.pins.truncate(i);
            self.pins.push((at, self.changes.len()));
        }
        if let ItemChange::QueueFirst(first) = change.what {
            let i = self.queue_marks.partition_point(|&(time, _)| time < at);
            self.queue_marks.truncate(i);
            self.queue_marks.push((at, first));
        }
        self.changes.push(change);
    }

    /// Whether the hold before its merge that stands on the item was set by the architect of its own project: the
    /// maker of the latest change that set it. One that no maker was kept for is not.
    pub fn architect_holds_before_merge(&self) -> bool {
        let maker = || {
            (self.changes().iter().rev())
                .find_map(|change| match change.what {
                    ItemChange::HoldsBeforeMerge(true) => Some(change.by.as_ref()),
                    _ => None,
                })
                .flatten()
        };
        self.holds_before_merge
            && matches!(maker(), Some(Actor::Architect { project, .. }) if Some(project) == self.project.as_ref())
    }

    /// The change that put it first in the queue, where it is: the latest [`ItemChange::QueueFirst`] made to it, which
    /// says why, who and when.
    pub fn queue_first_put(&self) -> Option<&Change> {
        if !self.queue_first {
            return None;
        }
        (self.changes.iter().rev()).find(|change| matches!(change.what, ItemChange::QueueFirst(_)))
    }

    /// Each time it was put first in the queue or taken back, in the order of their times, as [`put_first_at`] reads
    /// whether it was first at a time.
    pub fn queue_marks(&self) -> &[(Time, bool)] {
        &self.queue_marks
    }

    /// Each change made to it since it was added, in the order they were made: a change's number among them is its
    /// position plus one.
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    /// The positions of its changes in [`Item::changes()`], in the order of their times and, of one time, of their
    /// positions: what reads its changes by their times, such as a page of its record, finds a time in by halving, with
    /// no sort of every change.
    pub fn changes_by_time(&self) -> &[usize] {
        &self.by_time
    }

    /// Makes what the change does to the item, keeping no change: what it would stand as, were the change made.
    pub fn is(&mut self, what: &ItemChange) {
        match what {
            ItemChange::Title(title) => self.title.clone_from(title),
            ItemChange::Level(level) => self.level = Some(level.clone()),
            ItemChange::DependsOn(on) => {
                if let Err(at) = self.depends_on.binary_search(on) {
                    self.depends_on.insert(at, *on);
                    self.order.push(*on);
                }
            }
            ItemChange::NoLongerDependsOn(on) => {
                self.depends_on.retain(|kept| kept != on);
                self.order.retain(|kept| kept != on);
            }
            // Which dependency on the other item is its main one the store keeps, with every dependency on it.
            ItemChange::Main(_) => {}
            ItemChange::Tagged(tag) => {
                if let Err(at) = self.tags.binary_search(tag) {
                    self.tags.insert(at, tag.clone());
                }
            }
            ItemChange::Untagged(tag) => self.tags.retain(|kept| kept != tag),
            ItemChange::Continues(continues) => self.continues.clone_from(continues),
            ItemChange::Account(account) => self.account.clone_from(account),
            ItemChange::HoldsBeforeMerge(holds) => self.holds_before_merge = *holds,
            ItemChange::QueueFirst(first) => self.queue_first = *first,
            ItemChange::RepairsMain(failure) => self.repairs_main.clone_from(failure),
            ItemChange::Hold(why) => self.hold.clone_from(why),
            ItemChange::Order { item, to } => {
                // An item it does not depend on, or one put before one it does not depend on, moves nothing: the driver
                // refuses such a change before it is made. One put before itself stays where it is.
                let Some(from) = self.order.iter().position(|kept| kept == item) else {
                    return;
                };
                if let Place::Before(before) = to
                    && (before == item || !self.order.contains(before))
                {
                    return;
                }
                self.order.remove(from);
                let at = match to {
                    Place::First => 0,
                    Place::Last => self.order.len(),
                    Place::Before(before) => match self.order.iter().position(|kept| kept == before) {
                        Some(at) => at,
                        None => return,
                    },
                };
                self.order.insert(at, *item);
            }
        }
    }

    /// The account its work was pinned to at this time: the latest change made by then that pinned it or took the pin
    /// away says it; none where none was made, and the item was pinned to none.
    pub fn pin_at(&self, at: Time) -> Option<&str> {
        let n = self.pins.partition_point(|&(time, _)| time <= at);
        let (_, i) = self.pins[n.checked_sub(1)?];
        #[cfg(test)]
        PIN_READ.with(|read| read.set(read.get() + 1));
        match &self.changes[i].what {
            ItemChange::Account(pin) => pin.as_ref().map(|pin| pin.account.as_str()),
            _ => unreachable!("the pin index contains only account changes"),
        }
    }

    /// Times within these bounds at which the pin may have changed.
    pub fn pin_changes_in(&self, from: Time, until: Time) -> impl Iterator<Item = Time> + '_ {
        let first = self.pins.partition_point(|&(time, _)| time < from);
        self.pins[first..]
            .iter()
            .map(|&(time, _)| time)
            .take_while(move |&at| at <= until)
    }

    /// The change that put it on hold, where it is on hold itself: the latest [`ItemChange::Hold`] made to it, which
    /// gives [`Item::hold`] its reason and says who put the hold on and when. None where it is not on hold itself.
    pub fn held(&self) -> Option<&Change> {
        self.hold.as_ref()?;
        (self.changes.iter().rev()).find(|change| matches!(change.what, ItemChange::Hold(_)))
    }

    /// When each of its dependencies was made, by the item it depends on: as it was added, or as it last came to
    /// depend on that item, having not depended on it before. The same items as [`Item::depends_on`].
    pub fn dependencies_made(&self) -> BTreeMap<ItemNumber, Time> {
        let mut made: BTreeMap<ItemNumber, Time> = (self.first.depends_on.iter()).map(|on| (*on, self.added)).collect();
        for change in &self.changes {
            match &change.what {
                ItemChange::DependsOn(on) => {
                    made.entry(*on).or_insert(change.at);
                }
                ItemChange::NoLongerDependsOn(on) => {
                    made.remove(on);
                }
                _ => {}
            }
        }
        made
    }
}

/// Whether the item whose marks these are ([`Item::queue_marks`]) was put first in the queue at this time.
pub fn put_first_at(marks: &[(Time, bool)], at: Time) -> bool {
    let after = marks.partition_point(|&(time, _)| time <= at);
    after.checked_sub(1).is_some_and(|last| marks[last].1)
}

/// What a work is, apart from what is kept of it: whose it is and on what flow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkHead {
    pub number: WorkNumber,
    /// The item it is done for.
    pub item: ItemNumber,
    /// The name of the flow it runs on; the versions of it the work was put on are the work's own entries
    /// (`Work::flows`).
    pub flow: String,
    /// When it was added.
    pub added: Time,
}

pub(crate) fn add_item(db: &Connection, new: &First, at: Time) -> Result<ItemNumber, Fault> {
    // Every item the store has was added before the new one, so an item it has is one the new one may depend on.
    let depends_on: BTreeSet<ItemNumber> = new.depends_on.iter().copied().collect();
    for &on in &depends_on {
        if !exists(db, "SELECT 1 FROM items WHERE number = ?1", on.0)? {
            return Err(Fault::NoSuchDependency(on));
        }
    }
    execute(
        db,
        "INSERT INTO items (title, added, level, project, continues) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            new.title,
            at.0,
            new.level,
            new.project,
            new.continues.as_ref().map(Continues::kept)
        ],
    )?;
    let number = ItemNumber(db.last_insert_rowid().cast_unsigned());
    for on in depends_on {
        execute(
            db,
            "INSERT INTO depends_when_added (item, on_item) VALUES (?1, ?2)",
            params![number.0, on.0],
        )?;
    }
    let tags: BTreeSet<&String> = new.tags.iter().collect();
    for tag in tags {
        execute(
            db,
            "INSERT INTO tagged (item, tag) VALUES (?1, ?2)",
            params![number.0, tag],
        )?;
    }
    Ok(number)
}

/// Keeps each change of an item, after its earlier changes and in the order given, all at one time and for one reason.
/// An item it comes to depend on, or whose main dependency becomes its own, must be one the store has.
pub(crate) fn change(
    db: &Connection,
    at: Time,
    why: Option<&str>,
    by: Option<&Actor>,
    changes: &[(ItemNumber, ItemChange)],
) -> Result<(), Fault> {
    let by = by
        .map(|by| {
            serde_json::to_string(by).map_err(|e| Fault::Value {
                table: "item_changes",
                message: e.to_string(),
            })
        })
        .transpose()?;
    for (item, change) in changes {
        if !exists(db, "SELECT 1 FROM items WHERE number = ?1", item.0)? {
            return Err(Fault::NoSuchItem(*item));
        }
        if let ItemChange::DependsOn(on) | ItemChange::Main(on) = change
            && !exists(db, "SELECT 1 FROM items WHERE number = ?1", on.0)?
        {
            return Err(Fault::NoSuchDependency(*on));
        }
        let what = serde_json::to_string(change).map_err(|e| Fault::Value {
            table: "item_changes",
            message: e.to_string(),
        })?;
        let n: u64 =
            cached(db, "SELECT count(*) FROM item_changes WHERE item = ?1")?.query_row([item.0], |row| row.get(0))?;
        execute(
            db,
            "INSERT INTO item_changes (item, n, at, change, why, by) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![item.0, n + 1, at.0, what, why, by],
        )?;
    }
    Ok(())
}

pub(crate) fn items(db: &Connection) -> Result<Vec<Item>, Fault> {
    items_of(db, None)
}

/// The items of these numbers alone, each as it stands after its changes and as [`items`] gives it, in the order of
/// their numbers; every item where none are named. Only the rows of the items named are read.
pub(crate) fn items_of(db: &Connection, only: Option<&[u64]>) -> Result<Vec<Item>, Fault> {
    read(db, only, "by", "depends_when_added")
}

/// Every item as [`items`] gives it, read from a store that is being migrated before the migration that keeps who made
/// each change: a step of the store that goes with an earlier migration reads the items so, each change with no maker,
/// and the table of what each was added depending on by the name it had then.
pub(crate) fn items_before_makers_were_kept(db: &Connection) -> Result<Vec<Item>, Fault> {
    read(db, None, "NULL", "depends")
}

/// The items of these numbers as [`items_of`] gives them, the maker of each change read from this column, or from a
/// value where the store has no column of it yet; what each was added depending on is read from the table `added_on`.
fn read(db: &Connection, only: Option<&[u64]>, by: &str, added_on: &str) -> Result<Vec<Item>, Fault> {
    // The numbers are numbers of items, so writing them into the query quotes nothing.
    let among = |column: &str| match only {
        Some(numbers) => format!(
            " WHERE {column} IN ({})",
            numbers.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
        ),
        None => String::new(),
    };
    let mut changes: BTreeMap<u64, Vec<Change>> = BTreeMap::new();
    let mut query = db.prepare(&format!(
        "SELECT item, at, change, why, {by} FROM item_changes{} ORDER BY item, n",
        among("item")
    ))?;
    let rows = query.query_map([], |row| {
        Ok((
            row.get::<_, u64>(0)?,
            row.get::<_, u64>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, Option<String>>(4)?,
        ))
    })?;
    for row in rows {
        let (item, at, what, why, by) = row?;
        let by = by
            .map(|by| serde_json::from_str(&by))
            .transpose()
            .map_err(|e| Fault::Value {
                table: "item_changes",
                message: e.to_string(),
            })?;
        let what = serde_json::from_str(&what).map_err(|e| Fault::Value {
            table: "item_changes",
            message: e.to_string(),
        })?;
        changes.entry(item).or_default().push(Change {
            at: Time(at),
            what,
            why,
            by,
        });
    }
    let mut depends: BTreeMap<u64, Vec<ItemNumber>> = BTreeMap::new();
    let mut query = db.prepare(&format!(
        "SELECT item, on_item FROM {added_on}{} ORDER BY item, on_item",
        among("item")
    ))?;
    for row in query.query_map([], |row| Ok((row.get::<_, u64>(0)?, row.get::<_, u64>(1)?)))? {
        let (item, on) = row?;
        depends.entry(item).or_default().push(ItemNumber(on));
    }
    let mut tagged: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    let mut query = db.prepare(&format!(
        "SELECT item, tag FROM tagged{} ORDER BY item, tag",
        among("item")
    ))?;
    for row in query.query_map([], |row| Ok((row.get::<_, u64>(0)?, row.get::<_, String>(1)?)))? {
        let (item, tag) = row?;
        tagged.entry(item).or_default().push(tag);
    }
    let mut query = db.prepare(&format!(
        "SELECT number, title, added, level, project, continues FROM items{} ORDER BY number",
        among("number")
    ))?;
    let rows = query.query_map([], |row| {
        Ok((
            row.get::<_, u64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, u64>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, Option<String>>(5)?,
        ))
    })?;
    let mut items = Vec::new();
    for row in rows {
        let (number, title, added, level, project, continues) = row?;
        let continues = match continues {
            Some(kept) => Some(Continues::from_kept(&kept).ok_or_else(|| Fault::Value {
                table: "items",
                message: format!("an item continues {kept:?}, which is neither a branch nor a pull request"),
            })?),
            None => None,
        };
        let first = First {
            title,
            level,
            project,
            // default: an item with no rows of dependencies depends on none.
            depends_on: depends.remove(&number).unwrap_or_default(),
            // default: an item with no rows of tags has none.
            tags: tagged.remove(&number).unwrap_or_default(),
            continues,
        };
        // default: an item with no rows of changes has none.
        let changes = changes.remove(&number).unwrap_or_default();
        items.push(Item::new(ItemNumber(number), Time(added), first, changes));
    }
    Ok(items)
}

/// Adds the work of an item that was added in the same transaction.
pub(crate) fn add_work(db: &Connection, item: ItemNumber, flow: &str, at: Time) -> Result<WorkNumber, Fault> {
    execute(
        db,
        "INSERT INTO works (item, flow, added) VALUES (?1, ?2, ?3)",
        params![item.0, flow, at.0],
    )?;
    Ok(WorkNumber(db.last_insert_rowid().cast_unsigned()))
}

pub(crate) fn works(db: &Connection) -> Result<Vec<WorkHead>, Fault> {
    let mut query = cached(db, "SELECT number, item, flow, added FROM works ORDER BY number")?;
    let rows = query.query_map([], |row| {
        Ok(WorkHead {
            number: WorkNumber(row.get(0)?),
            item: ItemNumber(row.get(1)?),
            flow: row.get(2)?,
            added: Time(row.get(3)?),
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Refuses a work the store does not have.
pub(crate) fn known(db: &Connection, work: WorkNumber) -> Result<(), Fault> {
    if exists(db, "SELECT 1 FROM works WHERE number = ?1", work.0)? {
        Ok(())
    } else {
        Err(Fault::NoSuchWork(work))
    }
}

/// Whether the query finds a row for the number.
fn exists(db: &Connection, sql: &str, number: u64) -> Result<bool, Fault> {
    Ok(cached(db, sql)?.query_row([number], |_| Ok(())).optional()?.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_lookup_passes_over_no_unrelated_item_changes() {
        let first = First {
            title: "An item".into(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let change = |at, what| Change {
            at: Time(at),
            what,
            why: None,
            by: None,
        };
        let pin = change(
            1,
            ItemChange::Account(Some(Pin {
                account: "p".into(),
                program: "claude".into(),
            })),
        );
        let mut item = Item::new(ItemNumber(1), Time(0), first, vec![pin]);
        let reads = |item: &Item, at: Time| {
            PIN_READ.with(|read| read.set(0));
            assert_eq!(item.pin_at(at), Some("p"));
            PIN_READ.with(std::cell::Cell::get)
        };
        let before = reads(&item, Time(2));
        for at in 2..=1_000 {
            item.changed(change(at, ItemChange::Title("Still an item".into())));
        }
        assert_eq!(reads(&item, Time(1_001)), before);
    }

    /// An item that depends on items 1 and 2 as it is added, at time 0, after these changes.
    fn depending(changes: Vec<ItemChange>) -> Item {
        let first = First {
            title: "A parent".into(),
            level: None,
            project: None,
            depends_on: vec![ItemNumber(1), ItemNumber(2)],
            tags: Vec::new(),
            continues: None,
        };
        let changes = (changes.into_iter().zip(1..))
            .map(|(what, at)| Change {
                at: Time(at),
                what,
                why: None,
                by: None,
            })
            .collect();
        Item::new(ItemNumber(9), Time(0), first, changes)
    }

    fn numbers(order: &[ItemNumber]) -> Vec<u64> {
        order.iter().map(|n| n.0).collect()
    }

    #[test]
    fn the_order_of_what_an_item_depends_on_follows_its_changes() {
        // Added in the order of their numbers; a dependency made later comes last; one taken away leaves the order.
        let item = depending(vec![
            ItemChange::DependsOn(ItemNumber(5)),
            ItemChange::DependsOn(ItemNumber(3)),
            ItemChange::NoLongerDependsOn(ItemNumber(2)),
        ]);
        assert_eq!(numbers(&item.order), [1, 5, 3]);
        assert_eq!(numbers(&item.depends_on), [1, 3, 5]);
        // Moved before another, then to the end.
        let item = depending(vec![
            ItemChange::DependsOn(ItemNumber(3)),
            ItemChange::Order {
                item: ItemNumber(3),
                to: Place::Before(ItemNumber(1)),
            },
        ]);
        assert_eq!(numbers(&item.order), [3, 1, 2]);
        let item = depending(vec![ItemChange::Order {
            item: ItemNumber(1),
            to: Place::Last,
        }]);
        assert_eq!(numbers(&item.order), [2, 1]);
        let item = depending(vec![
            ItemChange::DependsOn(ItemNumber(3)),
            ItemChange::Order {
                item: ItemNumber(3),
                to: Place::First,
            },
        ]);
        assert_eq!(numbers(&item.order), [3, 1, 2]);
        // Moving an item it does not depend on, or before one it does not depend on, moves nothing.
        let item = depending(vec![
            ItemChange::Order {
                item: ItemNumber(7),
                to: Place::Before(ItemNumber(1)),
            },
            ItemChange::Order {
                item: ItemNumber(2),
                to: Place::Before(ItemNumber(7)),
            },
        ]);
        assert_eq!(numbers(&item.order), [1, 2]);
        // An item depended on again after it was taken away comes last.
        let item = depending(vec![
            ItemChange::NoLongerDependsOn(ItemNumber(1)),
            ItemChange::DependsOn(ItemNumber(1)),
        ]);
        assert_eq!(numbers(&item.order), [2, 1]);
    }

    // An item is first in the merge queue by its latest mark, the change that put it there is kept, and a past time
    // reads the mark as it stood then. Fails where a mark taken off still counts or its change is kept, or a past time
    // reads the latest mark.
    #[test]
    fn an_items_place_first_in_the_queue_is_its_latest_and_keeps_its_times() {
        let never = depending(Vec::new());
        assert!(!never.queue_first && never.queue_first_put().is_none());
        let put = depending(vec![ItemChange::QueueFirst(true)]);
        assert!(put.queue_first);
        assert_eq!(put.queue_first_put().map(|change| change.at), Some(Time(1)));
        // Put at time 1, taken off at time 2, put again at time 3.
        let again = depending(vec![
            ItemChange::QueueFirst(true),
            ItemChange::QueueFirst(false),
            ItemChange::QueueFirst(true),
        ]);
        assert_eq!(again.queue_first_put().map(|change| change.at), Some(Time(3)));
        let at = |time| put_first_at(again.queue_marks(), Time(time));
        assert_eq!([at(0), at(1), at(2), at(3)], [false, true, false, true]);
        let off = depending(vec![ItemChange::QueueFirst(true), ItemChange::QueueFirst(false)]);
        assert!(!off.queue_first && off.queue_first_put().is_none());
    }

    #[test]
    fn an_items_hold_is_its_latest() {
        assert_eq!(depending(Vec::new()).hold, None);
        let held = depending(vec![ItemChange::Hold(Some("Not before the release".into()))]);
        assert_eq!(held.hold.as_deref(), Some("Not before the release"));
        let lifted = depending(vec![ItemChange::Hold(Some("Later".into())), ItemChange::Hold(None)]);
        assert_eq!(lifted.hold, None);
    }

    // The change that put an item on hold says who put it on and when: the latest hold made, however many came before
    // it and whatever changes came after; an item taken off hold has none.
    #[test]
    fn the_change_that_put_an_item_on_hold_is_its_latest_hold() {
        assert_eq!(depending(Vec::new()).held(), None);
        let held = depending(vec![
            ItemChange::Hold(Some("Later".into())),
            ItemChange::Hold(None),
            ItemChange::Hold(Some("Not before the release".into())),
            ItemChange::Title("Renamed".into()),
        ]);
        let put = held.held().map(|change| (change.at, &change.what));
        assert_eq!(
            put,
            Some((Time(3), &ItemChange::Hold(Some("Not before the release".into()))))
        );
        let lifted = depending(vec![ItemChange::Hold(Some("Later".into())), ItemChange::Hold(None)]);
        assert_eq!(lifted.held(), None);
    }
}
