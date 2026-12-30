//! Which items run, and the slots the started works hold (decisions `the-running-scope-is-the-owners`,
//! `a-hold-is-kept-on-its-item-and-inherited-when-all-dependents-are-on-hold` and `slots-in-the-scheduler`).
//!
//! An item runs while it is in the running scope the owner opens and closes and is not on hold
//! ([`store::standing`]). The driver writes that into each work that has not ended as a version of its block of
//! [`RUNNING`], where the block says otherwise: as the work is added, as the driver opens, and before it gives the
//! slots, after anything that can change it (an item changed, added or ended, the scope opened or closed). It reaches
//! the walk as a datum, as what the work depends on does (decision `dependencies-reach-the-walk-as-a-datum`). The walk
//! holds back the work's rounds while the value is not [`RUNNING_NOW`] ([`decide::Decision::Stopped`]).
//!
//! A work holds a slot of its project from when the driver gives it one until the driver takes it back, whatever it
//! waits for meanwhile: its review, its check and merge, or the owner's answer. Each give and take is kept with the
//! work's records ([`Event::SlotHeld`]). The driver takes a slot back from a work whose item no longer runs or whose
//! block of [`DEPENDENCIES`] says it waits for items, once no round of it that takes a slot is under way; the engine's
//! pause of a work takes nothing back. A round that takes a slot under way is a slot held, as it was before slots were
//! kept with the records. Free slots go first to the works that have begun, run and wait for no items, whatever they
//! do next, then to the works the walk would begin a round that takes one of; each in the order of the items of the
//! project ([`store::standing::Items::positions`]).

use std::collections::{BTreeMap, BTreeSet};

use decide::{BlockId, End};
use engine::Event;
use flow::Compiled;
use flow::agents::fill;
use store::standing::{ItemStanding, Items};
use store::{ItemNumber, ScopeRecord, WorkNumber};
use work::{Actor, Time, Work};

use crate::{
    DEPENDENCIES, Driver, Failed, Fault, Held, ON_HOLD, OUT, RUNNING, RUNNING_NOW, Source, Standing, Todo, WAITING,
};

impl Driver {
    /// The items of the works the driver holds, read for where each stands among the others ([`store::standing`]):
    /// those whose works have ended as ended, and the scope as the driver holds it.
    pub fn standings(&self) -> Items<'_> {
        let lookup = |item| {
            (self.of_item.get(&item))
                .and_then(|work| self.works.get(work))
                .map(|held| &held.item)
        };
        Items::kept(lookup, &self.works.items, &self.scope)
    }

    /// The place of each work in the order its slots are given in: the place of its item in its project's order
    /// ([`Items::positions`]), from the project's root, the work of a flow whose items stand at a root. A work of a
    /// project with no root, or of no project, comes after them all.
    pub(crate) fn places(&self, items: &Items<'_>) -> BTreeMap<WorkNumber, usize> {
        let mut places = BTreeMap::new();
        let roots = (self.works.unsettled()).filter(|held| held.on.architect() && held.standing == Standing::Going);
        for root in roots {
            for (item, place) in items.positions(root.item.number) {
                if let Some(work) = self.of_item.get(&item) {
                    places.insert(*work, place);
                }
            }
        }
        places
    }

    /// The items open in the running scope, as the driver holds it.
    pub fn scope(&self) -> &BTreeSet<ItemNumber> {
        &self.scope
    }

    /// How an item of the project added under these items stands, as those of its project that have not ended leave it:
    /// on hold where each of them is, by the hold of the first of them by number; else in the running scope where one of
    /// them is in it and not on hold. An item added under none of its project, a project's root, is in the scope only
    /// once it is opened.
    pub(crate) fn standing_under(&self, project: Option<&str>, under: &[ItemNumber]) -> ItemStanding {
        let items = self.standings();
        let mut going: Vec<ItemNumber> = (under.iter().copied())
            .filter(|item| !items.ended(*item))
            .filter(|item| items.item(*item).is_some_and(|it| it.project.as_deref() == project))
            .collect();
        going.sort();
        let holds: Option<Vec<_>> = going.iter().map(|item| items.hold_of(*item)).collect();
        if let Some(first) = holds.and_then(|holds| holds.into_iter().next()) {
            return ItemStanding::OnHold(first);
        }
        match (going.iter()).any(|item| items.in_scope(*item) && items.hold_of(*item).is_none()) {
            true => ItemStanding::Running,
            false => ItemStanding::Out,
        }
    }

    /// The write that brings the work's block of [`RUNNING`] to say how its item stands, where it says otherwise.
    pub(crate) fn running_wanted(&self, items: &Items<'_>, held: &Held) -> Option<Event> {
        block_running(&held.flow, &items.standing(held.item.number), &held.work)
    }

    /// Writes into each work going on the version of its block of [`RUNNING`] that says how its item stands, where the
    /// block says otherwise, each work stepped on it in the order of the works' numbers; what is to be done is added to
    /// `todos`.
    pub(crate) fn bring_running(&mut self, now: Time, todos: &mut Vec<Todo>) -> Result<(), Fault> {
        let writes: Vec<(WorkNumber, Event)> = {
            let items = self.standings();
            (self.works.unsettled_numbered())
                .filter(|(_, held)| held.standing == Standing::Going)
                .filter_map(|(number, held)| self.running_wanted(&items, held).map(|event| (*number, event)))
                .collect()
        };
        for (number, event) in writes {
            self.step_one(now, number, (Source::Running, event), false, todos)?;
        }
        Ok(())
    }

    /// How the item stands as to running, as the driver holds the items and the running scope; none where it holds no
    /// such item.
    pub fn standing_of(&self, item: ItemNumber) -> Option<ItemStanding> {
        self.of_item
            .contains_key(&item)
            .then(|| self.standings().standing(item))
    }

    /// The works of the project's items that have not ended, those at fault among them, but its root's, in the order
    /// its free slots go in ([`Items::positions`]), each with how it stands; none where the project has no root.
    pub fn project_order(&self, project: &str) -> Vec<Ordered> {
        let items = self.standings();
        let root = (self.works.unsettled()).find(|held| {
            held.on.architect() && held.standing == Standing::Going && held.item.project.as_deref() == Some(project)
        });
        let Some(root) = root.map(|held| held.item.number) else {
            return Vec::new();
        };
        let mut placed: Vec<(usize, ItemNumber)> = (items.positions(root).into_iter())
            .map(|(item, place)| (place, item))
            .collect();
        placed.sort_unstable();
        (placed.into_iter())
            .filter(|(_, item)| *item != root)
            .filter_map(|(_, item)| {
                let work = *self.of_item.get(&item)?;
                let held = self.works.going(&work)?;
                (!held.on.stands_at_root() && !matches!(held.standing, Standing::Ended(_))).then(|| Ordered {
                    work,
                    standing: items.standing(item),
                    slot: holds_slot(held),
                    waits: waits_for_items(&held.flow, &held.work),
                })
            })
            .collect()
    }

    /// The items an item depends on, whichever project they are of, in its order of them: first those that have not
    /// ended, each with its place among them and how it stands as the project's order lists it ([`Ordered`]), then
    /// those that have, each with how it ended. None where the driver holds no such item.
    pub fn layer(&self, parent: ItemNumber) -> Option<Layer> {
        let held = self.works.get(self.of_item.get(&parent)?)?;
        let items = self.standings();
        let (mut going, mut ended) = (Vec::new(), Vec::new());
        for on in &held.item.order {
            let Some(work) = self.of_item.get(on) else {
                continue;
            };
            let Some(kept) = self.works.get(work) else {
                continue;
            };
            match (&kept.standing, self.works.going(work)) {
                (Standing::Ended(end), _) => ended.push(Layered::Ended { work: *work, end: *end }),
                // A work that has not ended is not settled.
                (_, None) => continue,
                (_, Some(kept)) => going.push(Layered::Going {
                    place: going.len() + 1,
                    ordered: Ordered {
                        work: *work,
                        standing: items.standing(*on),
                        slot: holds_slot(kept),
                        waits: waits_for_items(&kept.flow, &kept.work),
                    },
                }),
            }
        }
        going.extend(ended);
        Some(Layer {
            project: held.item.project.clone(),
            items: going,
        })
    }

    /// The roots of the projects, the items of the works of flows whose items stand at a root that have not ended: what
    /// opening everything opens.
    pub fn roots(&self) -> BTreeSet<ItemNumber> {
        (self.works.unsettled())
            .filter(|held| held.on.stands_at_root() && held.standing == Standing::Going)
            .map(|held| held.item.number)
            .collect()
    }

    /// The items that have not ended and run now.
    pub fn running_items(&self) -> BTreeSet<ItemNumber> {
        let items = self.standings();
        (self.works.unsettled())
            .filter(|held| held.standing == Standing::Going)
            .map(|held| held.item.number)
            .filter(|item| items.standing(*item) == ItemStanding::Running)
            .collect()
    }

    /// What an open did, read after it against the items that ran before it ([`Driver::running_items`]): per project,
    /// how many items run now that did not, and how many of those wait for items; the items of other projects those
    /// wait for that do not run; and the hold on the item opened, where `named` is one and is on hold.
    pub fn opened(&self, before: &BTreeSet<ItemNumber>, named: Option<ItemNumber>) -> Opened {
        let items = self.standings();
        let mut projects: BTreeMap<Option<String>, (usize, usize)> = BTreeMap::new();
        let mut awaited: BTreeMap<ItemNumber, Awaited> = BTreeMap::new();
        let newly = self.running_items();
        for number in newly.difference(before) {
            let Some(held) = self.of_item.get(number).and_then(|work| self.works.going(work)) else {
                continue;
            };
            let count = projects.entry(held.item.project.clone()).or_default();
            count.0 += 1;
            if !waits_for_items(&held.flow, &held.work) {
                continue;
            }
            count.1 += 1;
            for on in &held.item.depends_on {
                let Some(other) = items.item(*on) else {
                    continue;
                };
                if other.project == held.item.project || items.ended(*on) {
                    continue;
                }
                let hold = match items.standing(*on) {
                    ItemStanding::Running => continue,
                    ItemStanding::OnHold(hold) => Some(hold.from),
                    ItemStanding::Out => None,
                };
                awaited.insert(
                    *on,
                    Awaited {
                        item: *on,
                        project: other.project.clone(),
                        hold,
                    },
                );
            }
        }
        Opened {
            projects: (projects.into_iter())
                .map(|(project, (running, waiting))| OpenedProject {
                    project,
                    running,
                    waiting,
                })
                .collect(),
            awaited: awaited.into_values().collect(),
            held: named.and_then(|item| items.hold_of(item)).map(|hold| hold.from),
        }
    }

    /// Opens the item in the running scope, at the time the caller's clock gives, as the owner or a session asks: the
    /// item and every item of its project it depends on, directly or through running items, run where they are not on
    /// hold, and their works are given the free slots. A project's architect does not open items: it orders them and puts them on hold. An item open
    /// already is no change, and nothing is kept.
    pub fn open_item(&mut self, now: Time, item: ItemNumber, by: &Actor) -> Result<Vec<Todo>, Failed> {
        self.scope_change(now, vec![Some(item)], true, by)
    }

    /// Opens the root of every project ([`Driver::roots`]), as [`Driver::open_item`] opens one: everything runs that is
    /// not on hold, each project's architect among it. Every root open already is no change.
    pub fn open_all(&mut self, now: Time, by: &Actor) -> Result<Vec<Todo>, Failed> {
        let roots = self.roots().into_iter().map(Some).collect();
        self.scope_change(now, roots, true, by)
    }

    /// Closes the item in the running scope, as [`Driver::open_item`] opens it: the items it brought into the scope run
    /// no more unless another open item brings them. A round under way ends, and a work checking or merging goes on to its
    /// end. An item not open is no change.
    pub fn close_item(&mut self, now: Time, item: ItemNumber, by: &Actor) -> Result<Vec<Todo>, Failed> {
        self.scope_change(now, vec![Some(item)], false, by)
    }

    /// Closes every item in the running scope, as [`Driver::close_item`] closes one: nothing runs until an item is
    /// opened. With none open it is no change.
    pub fn close_all(&mut self, now: Time, by: &Actor) -> Result<Vec<Todo>, Failed> {
        self.scope_change(now, vec![None], false, by)
    }

    /// Opens or closes each item, or closes every item for a `None`, each that changes the scope kept as a record of
    /// it, then brings every work's block of [`RUNNING`] up to date and gives the free slots. Where none changes it,
    /// nothing is kept.
    fn scope_change(
        &mut self,
        now: Time,
        items: Vec<Option<ItemNumber>>,
        open: bool,
        by: &Actor,
    ) -> Result<Vec<Todo>, Failed> {
        self.going()?;
        if matches!(by, Actor::Architect { .. }) {
            return Err(Failed::ScopeIsTheOwners);
        }
        if let Some(item) = items.iter().flatten().find(|item| !self.of_item.contains_key(item)) {
            return Err(Failed::NoSuchItem(*item));
        }
        let changes: Vec<Option<ItemNumber>> = (items.into_iter())
            .filter(|item| match item {
                Some(item) => self.scope.contains(item) != open,
                None => !self.scope.is_empty(),
            })
            .collect();
        if changes.is_empty() {
            return Ok(Vec::new());
        }
        let scoped = self.open_watch_by(Some(by))?;
        let done = self.scope_change_in_scope(now, &changes, open, by);
        self.close_watch(scoped, done)
    }

    /// [`Driver::scope_change`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn scope_change_in_scope(
        &mut self,
        now: Time,
        changes: &[Option<ItemNumber>],
        open: bool,
        by: &Actor,
    ) -> Result<Vec<Todo>, Failed> {
        for (kept, item) in changes.iter().enumerate() {
            let record = ScopeRecord {
                item: *item,
                open,
                at: now,
                by: Some(by.clone()),
            };
            if let Err(fault) = self.store.keep_scope(&record) {
                return Err(self.stop(Fault::Store(fault), kept > 0));
            }
            match item {
                Some(item) if open => {
                    self.scope.insert(*item);
                }
                Some(item) => {
                    self.scope.remove(item);
                }
                None => self.scope.clear(),
            }
        }
        // A work that comes to run while no work went on may be the first to need the account a check found well: the
        // move is looked at once it goes on, as it is where a work is let on, and every work is looked at again where
        // the wait every work shares moved with it.
        let first_to_go_on = open && self.no_work_goes_on();
        let outages = self.outages();
        let mut todos = Vec::new();
        if let Err(fault) = self.bring_running(now, &mut todos) {
            return Err(self.stop(fault, true));
        }
        if first_to_go_on && !self.no_work_goes_on() {
            if let Err(fault) = self.move_if_due(now) {
                return Err(self.stop(fault, true));
            }
            if self.outages() != outages {
                match self.look(now) {
                    Ok(more) => todos.extend(more),
                    Err(fault) => return Err(self.stop(fault, true)),
                }
            }
        }
        self.filled_after(now, todos)
    }

    /// Keeps each work's slot as what it holds says, before the free slots are given: a work with a round under way that
    /// takes a slot holds one, which is kept where it was not; and one that no longer goes on as a work whose item runs
    /// ([`goes_on_as_running`]), or that waits for items, gives back the one it holds once no such round of it is under
    /// way. What is to be done is added to `todos`.
    pub(crate) fn settle_slots(&mut self, now: Time, todos: &mut Vec<Todo>) -> Result<(), Fault> {
        let changes: Vec<(WorkNumber, bool)> = (self.works.unsettled_numbered())
            .filter(|(_, held)| held.standing == Standing::Going && held.on.installed())
            .filter_map(|(number, held)| {
                let given = given_slot(&held.work);
                let under_way = decide::taking_slot(&held.flow.flow, &held.work.records);
                if under_way {
                    return (!given).then_some((*number, true));
                }
                let goes_on =
                    !crate::mq::waits(held) && goes_on_as_running(held) && !waits_for_items(&held.flow, &held.work);
                (given && !goes_on).then_some((*number, false))
            })
            .collect();
        for (number, holds) in changes {
            self.step_one(now, number, (Source::Slot, Event::SlotHeld { holds }), false, todos)?;
        }
        Ok(())
    }
}

/// What an open did ([`Driver::opened`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    /// The projects with items that came to run, by name.
    pub projects: Vec<OpenedProject>,
    /// The items of other projects that items which came to run wait for and that do not run, by number.
    pub awaited: Vec<Awaited>,
    /// The item whose hold keeps the item opened from running, where one item was opened and is on hold.
    pub held: Option<ItemNumber>,
}

/// The items of a project that came to run by an open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedProject {
    pub project: Option<String>,
    pub running: usize,
    /// How many of them wait for items they depend on.
    pub waiting: usize,
}

/// An item of another project that an item which came to run waits for, and that does not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Awaited {
    pub item: ItemNumber,
    pub project: Option<String>,
    /// The item whose hold it is on, or none where it is outside the running scope.
    pub hold: Option<ItemNumber>,
}

/// A work of an item of a project that has not ended, as the project's order lists it ([`Driver::project_order`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ordered {
    pub work: WorkNumber,
    /// How its item stands as to running.
    pub standing: ItemStanding,
    /// Whether it holds a slot of its project.
    pub slot: bool,
    /// Whether its block of dependencies says it waits for items it depends on.
    pub waits: bool,
}

/// The items an item depends on, in its order of them ([`Driver::layer`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// The project of the item, none for one added before items had projects.
    pub project: Option<String>,
    pub items: Vec<Layered>,
}

/// An item of a layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layered {
    /// Its work has not ended: its place among the items of the layer that have not, counted from 1, and how its work
    /// stands as the project's order lists it.
    Going { place: usize, ordered: Ordered },
    /// Its work ended so: it has no place in the order.
    Ended { work: WorkNumber, end: End },
}

/// Whether the work holds a slot: the driver gave it one and has not taken it back, while it is going on, or a round of
/// it that takes one is under way.
pub(crate) fn holds_slot(held: &Held) -> bool {
    let given = held.standing == Standing::Going && given_slot(&held.work);
    given || (held.deciding()).is_some_and(|flow| decide::taking_slot(&flow.flow, &held.work.records))
}

/// Whether the latest of the work's gives and takes of a slot is a give.
fn given_slot(work: &Work) -> bool {
    work.records.slot_holds.last().is_some_and(|hold| hold.holds)
}

/// Whether the work's item runs, as the work's block of [`RUNNING`] says: its value is its default, or the flow has
/// no such block.
pub(crate) fn runs(flow: &Compiled, work: &Work) -> bool {
    decide::stop_value(&flow.flow, &work.records).is_none()
}

/// Whether the work was reopened since the latest version of its block of [`RUNNING`], which then says how its item
/// stood before the work ended, and is written again ([`block_running`]); never where the flow has no such block.
pub(crate) fn stale(flow: &Compiled, work: &Work) -> bool {
    let Some((block, _)) = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(RUNNING)) else {
        return false;
    };
    let r = &work.records;
    // A block never written says nothing of before a reopen: a work with none is written one as it is looked at.
    decide::latest_version(r, block, None).is_some_and(|at| r.reopens.iter().any(|reopen| *reopen > at))
}

/// Whether the work goes on as one whose item runs: its item runs, or it finishes in its project's queue to check and
/// merge, having stood in it as its item stopped running ([`decide::queued_as_stopped`]), and keeps its slot there as
/// a work whose item runs does. Only a work that stands in the queue now is read for the second.
pub(crate) fn goes_on_as_running(held: &Held) -> bool {
    runs(&held.flow, &held.work)
        || (held.turned.now().is_some() && decide::queued_as_stopped(&held.flow.flow, &held.work.records))
}

/// Whether the work's block of [`DEPENDENCIES`] says it waits for items.
pub(crate) fn waits_for_items(flow: &Compiled, work: &Work) -> bool {
    let Some((block, _)) = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(DEPENDENCIES))
    else {
        return false;
    };
    value_of(work, block).as_deref() == Some(WAITING)
}

/// The value of the latest version of the block, where it has one with a value.
fn value_of(work: &Work, block: &BlockId) -> Option<String> {
    let at = decide::latest_version(&work.records, block, None)?;
    decide::version_view(&work.records, block, at)?.value
}

/// The write of the flow's block of [`RUNNING`] that makes it say how the work's item stands, in the words its
/// definition gives (`writes`); none where the flow has no such block, or the block says so already and the work was
/// not reopened since: a work reopened is written the block again, as its item may have come to stand otherwise while
/// it had ended, and what it said before is not read as said of the work reopened ([`stale`]).
pub(crate) fn block_running(flow: &Compiled, standing: &ItemStanding, work: &Work) -> Option<Event> {
    let (block, declared) = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(RUNNING))?;
    let says = |name: &str| declared.writes.must(name);
    let (value, content) = match standing {
        ItemStanding::Running => (RUNNING_NOW, says(RUNNING_NOW).to_string()),
        ItemStanding::OnHold(hold) => (
            ON_HOLD,
            fill(
                says(ON_HOLD),
                &[("item", &hold.from.to_string()), ("reason", &hold.reason)],
            ),
        ),
        ItemStanding::Out => (OUT, says(OUT).to_string()),
    };
    let current = decide::latest_version(&work.records, block, None)
        .and_then(|at| decide::version_view(&work.records, block, at));
    // A work with no version is written one whatever its item's standing, so that each work says from then on what the
    // engine read of it: what held works before the block was written is read until its first version
    // ([`decide::retired_pause_before`]).
    if let Some(version) = current {
        let reopened = work.records.reopens.iter().any(|at| *at > version.at);
        if version.value.as_deref() == Some(value)
            && crate::version_says(work, block, Some(version.at), &content)
            && !reopened
        {
            return None;
        }
    }
    Some(Event::Wrote {
        block: block.clone(),
        by: decide::Outsider::Outside,
        content,
        matters: true,
        value: Some(value.to_string()),
    })
}
