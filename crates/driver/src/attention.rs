//! What needs whoever plans the work, as the records of every work say it: the owner's assistant and an architect.
//!
//! A line is a work that stands where only someone outside its flow can move it, with since when it stands so: it
//! ended; it waits on the owner, for what the one definition of that names ([`crate::owner`]), the
//! engine's pause among it, and a work that ended and could not let go of what it held, which the engine paused saying
//! why; it is stalled, no cell able to write what it waits for; it waits for items none of which is going on; it waits
//! for the overseer to write what ends a step, with the items it still waits for as well; or its records cannot be
//! those of a work. A work going on from one cell to the next is nothing for the planner, and neither is one outside
//! the running scope, nor one its item's hold holds back, whatever else it waits for but the owner: the hold is the
//! choice of whoever keeps the items. One line is about no work: the wait every work shares, while no agent's round
//! begins; a work whose round it holds is going on. A wait for a slot is going on. Another line is about no work
//! either: the main branch of a project is red on a test ([`crate::red_main`]) or on a nightly workflow
//! ([`crate::nightly`]), since the red began; a red that comes back after main moved on, with no test having passed on
//! it between, is the same red, since the same time. A nightly workflow that has not run as it usually does, or that
//! GitHub refused, is another line about no work, since its latest reading. An observation the engine added is a line
//! of its own kind too, for a work that had ended, or whose round is being stopped, and could not take what happened to
//! it: the engine could not pause it, and the observation stands until an item whose work is not cancelled takes it in,
//! or it is deleted.
//! A move of the agents from one account to another that the engine made at a usage limit is no line: it is an event
//! that needs no answer, which stands for no one to do anything about, so the interface tells it once as it comes, from
//! [`Driver::moves_since`], reading only the moves since the time it has told up to.
//!
//! A work the driver stopped is at fault from the time it stopped. Other standings and their times come from the
//! records: a work stands so from the first moment after which it has stood so without a break. The engine's
//! observations are read beside the works. What of the lines is given when, and what else
//! needs the planner, is the interface's to say (crate `web`, module `attention`): it gives what a mark has not seen of
//! what stands, by these times.
//!
//! A read works out of each work only what changed since the read before it ([`Stood`]). How a work stands is worked
//! out again only where the driver holds the work otherwise than it did ([`Driver::revision`]). Records are only
//! added to, so how the work stood at a moment is
//! decided once, and stays while the work is on one version. Whatever a line says of more than one work is read again
//! each time: the waits every work shares, a red main, the items a work waits for, and the observations the engine
//! added.

use std::collections::{BTreeMap, BTreeSet};

use decide::{CellId, Condition, Decision, End, Maker, RecordFault, Room, Seq, Waited, decide_before};

use crate::nightly::{Failure, Reason, Unknown};
use crate::owner::{self, Shared};
use crate::red_main::{RedCheck, RedTest, RedWorkflow};
use store::{ItemNumber, WorkNumber};
use work::{Moment, Time};

use crate::{Brief, DEPENDENCIES, Driver, Fault, Held, Kept, Outage};

/// Something for the planner, and since when it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub heed: Heed,
    /// When it came to stand so: the time of the first moment after which it has without a break.
    pub since: Time,
}

/// What is for the planner, in the order of how pressing it is. What a work waits for, or why the engine paused it, is
/// its decision, which its view gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heed {
    /// No agent's round of any work begins: a round failed for a cause every work shares. It is about no work.
    Agents { outage: Outage },
    /// The main branch of the project is red on these tests, checks and workflows, which the check before a merge found
    /// failing on its head; these works wait for it to pass. It is about no work.
    MainRed {
        project: String,
        tests: Vec<RedTest>,
        /// The checks the project's fast workflow runs by name that fail on its head.
        checks: Vec<RedCheck>,
        /// The full workflows that fail on its head.
        workflows: Vec<RedWorkflow>,
        works: Vec<WorkNumber>,
        /// The nightly workflows of the project that failed on main, which no work waits for.
        nightly: Vec<Failure>,
        /// The runs of CI that found what fails so, each once, by its address where the project's host has one, else
        /// its number.
        runs: Vec<String>,
    },
    /// A nightly workflow of the project is not known to be as it should be: it has not run on main as it usually does,
    /// or GitHub refused what the engine asked of it, which no wait mends ([`Unknown::is_for_the_planner`]). It is about no
    /// work.
    NightlyUnknown {
        project: String,
        workflow: String,
        reason: Reason,
    },
    /// The engine added this observation, and no item has taken it in: it stands until one does or it is deleted. It
    /// was added for a work that had ended, or whose round is being stopped, and could not take what happened to it, or
    /// it says that a step became slower, or that a CI machine's load went past the line of its own history. It is the
    /// work's where it has one, though the work is no one's to move; a step that became slower from a commit no work
    /// merged has none, and a machine's load is no work's.
    Observed {
        observation: u64,
        title: Option<String>,
        work: Option<WorkNumber>,
    },
    /// The work cannot go on because the walk or the driver found a fault.
    Fault { work: WorkNumber },
    /// The work waits on the owner, for what the one definition of that names ([`crate::owner`]).
    ForAPerson { work: WorkNumber },
    /// The work is stalled: no cell will write what it waits for, and nothing pauses it.
    Stalled { work: WorkNumber },
    /// The work waits for the overseer to write these blocks, a session outside the engine, whatever else it waits for:
    /// the step the work stands for is the overseer's to do, once the items it depends on, these, have ended.
    ForTheOverseer {
        work: WorkNumber,
        blocks: Vec<String>,
        items: Vec<ItemNumber>,
    },
    /// The work waits for these items, none of which is going on.
    ItemsNotGoingOn { work: WorkNumber, items: Vec<NotGoingOn> },
    /// The work ended.
    Ended { work: WorkNumber, end: End },
}

/// An item a work waits for that is not going on, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotGoingOn {
    pub item: ItemNumber,
    pub why: Stuck,
}

/// Why an item a work waits for is not going on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuck {
    /// The engine paused its work, as after a round that failed, and a person lets it on.
    Paused,
    /// It is on hold, by its own hold or by the holds of every item of its project that depends on it.
    OnHold,
    /// Its work waits on the owner.
    ForAPerson,
    /// Its work is stalled.
    Stalled,
    /// Its work waits in turn for items none of which is going on.
    ItemsNotGoingOn,
    /// It is outside the running scope, which the item that waits for it is in.
    OutOfScope,
    /// The walk found faulty records or the driver stopped its work at fault.
    Fault,
}

impl Driver {
    /// Every line for the planner that stands now, the works that ended among them, each since when it stands so: the
    /// most pressing first, then the longest standing, then by the work's number. None where the driver stopped, by
    /// the fault that stopped it. What was worked out of a work is kept for the next read ([`Stood`]).
    pub fn attention(&self) -> Result<Vec<Line>, Fault> {
        self.attention_since(Some(Time(0)))
    }

    /// The lines of [`Driver::attention`], with those of the settled works that ended only from the time `from` on, and
    /// none of them where there is none: what an answer to a mark gives, at a cost that does not grow with the works
    /// that ended before it.
    pub fn attention_since(&self, from: Option<Time>) -> Result<Vec<Line>, Fault> {
        self.bring_settled();
        self.attention_by(&mut self.stood.borrow_mut(), Some(from))
    }

    /// The same lines ([`Driver::attention`]), with nothing that was kept used and nothing kept: what the lines read
    /// from what was kept must equal.
    pub fn attention_afresh(&self) -> Result<Vec<Line>, Fault> {
        self.attention_by(&mut BTreeMap::new(), None)
    }

    /// The works the lines for what waits are read of: those not settled, and the settled ones that stand otherwise than
    /// ended, as one with a question put to a person.
    pub fn listening_works(&self) -> BTreeSet<WorkNumber> {
        self.bring_settled();
        let settled = self.settled_lines.borrow();
        (self.works.unsettled_numbered().map(|(number, _)| *number))
            .chain(settled.other.keys().copied())
            .collect()
    }

    /// When the settled work ended; none for a work that is not settled or stands otherwise than ended.
    pub fn settled_ended_at(&self, number: WorkNumber) -> Option<Time> {
        self.bring_settled();
        self.settled_lines.borrow().ended_at.get(&number).copied()
    }

    /// The settled works that ended from this time on, each with when it ended.
    pub fn settled_ended_since(&self, from: Time) -> Vec<(WorkNumber, Time)> {
        self.bring_settled();
        let settled = self.settled_lines.borrow();
        (settled.ended.range((from, WorkNumber(0))..))
            .map(|(&(at, work), _)| (work, at))
            .collect()
    }

    /// The items that stand at a root with no parent ([`crate::parentless`]), each with the works of the items of its
    /// project that depend on it and have ended.
    pub fn parentless_items(&self) -> Vec<(ItemNumber, Vec<WorkNumber>)> {
        self.bring_settled();
        let settled = self.settled_lines.borrow();
        (settled.parentless.iter())
            .map(|item| {
                let ended = (self.dependents_in_project(*item))
                    .filter(|(_, held)| has_ended(held))
                    .map(|(number, _)| number)
                    .collect();
                (*item, ended)
            })
            .collect()
    }

    /// The works of the items of the item's project that depend on it.
    fn dependents_in_project(&self, item: ItemNumber) -> impl Iterator<Item = (WorkNumber, &Brief)> {
        let project = (self.of_item.get(&item))
            .and_then(|work| self.works.get(work))
            .map(|held| held.item.project.as_deref());
        (self.works.items.dependents(item).iter())
            .filter_map(|on| self.of_item.get(on))
            .filter_map(|number| self.works.read(*number).map(|held| (*number, held)))
            .filter(move |(_, held)| Some(held.item.project.as_deref()) == project)
    }

    /// Whether the item stands at a root with no parent, as [`crate::parentless`] has it.
    fn stands_alone(&self, item: ItemNumber) -> bool {
        let Some(held) = (self.of_item.get(&item)).and_then(|work| self.works.read(*work)) else {
            return false;
        };
        let over = has_ended(held);
        !held.on.stands_at_root()
            && !(self.dependents_in_project(item)).any(|(_, dependent)| over || !has_ended(dependent))
    }

    /// Takes what the works changed since gained into what is kept of the settled works and of the items at a root.
    pub(crate) fn bring_settled(&self) {
        let mut kept = self.settled_lines.borrow_mut();
        let kept = &mut *kept;
        let (changed, seen) = self.works.changed_since(kept.seen);
        let changed: Vec<WorkNumber> = changed.collect();
        kept.seen = seen;
        let mut recheck = BTreeSet::new();
        for number in changed {
            // A work whose records were let go was taken in as it is.
            if self.works.left(&number).is_some() {
                continue;
            }
            if let Some(at) = kept.ended_at.remove(&number) {
                kept.ended.remove(&(at, number));
            }
            kept.other.remove(&number);
            let was = kept.depends.remove(&number);
            let now = self.works.get(&number).map(|held| Taken {
                item: held.item.number,
                depends_on: held.item.depends_on.clone(),
                ended: has_ended(held),
            });
            // What an item stands over is read again only where it came to stand over it or ceased to, or where the
            // item ended or was reopened, so that a change of one that holds many reads none of them.
            recheck.extend(was.iter().chain(&now).map(|taken| taken.item));
            match (&was, &now) {
                (Some(was), Some(now)) if was.ended == now.ended => {
                    let was: BTreeSet<&ItemNumber> = was.depends_on.iter().collect();
                    let now: BTreeSet<&ItemNumber> = now.depends_on.iter().collect();
                    recheck.extend(was.symmetric_difference(&now).map(|item| **item));
                }
                _ => recheck.extend(
                    was.iter()
                        .chain(&now)
                        .flat_map(|taken| taken.depends_on.iter().copied()),
                ),
            }
            let Some(now) = now else {
                continue;
            };
            kept.depends.insert(number, now);
            if self.works.is_unsettled(&number) || self.fault().is_some() {
                continue;
            }
            let Some(held) = self.works.whole(&number) else {
                continue;
            };
            let mut stood = BTreeMap::new();
            let mut reader = self.reader_of(&mut stood, std::iter::once(held));
            let Some((rank, line)) = reader.line(number) else {
                continue;
            };
            match line.heed {
                Heed::Ended { end, .. } => {
                    kept.ended.insert((line.since, number), end);
                    kept.ended_at.insert(number, line.since);
                }
                _ => {
                    kept.other.insert(number, (rank, line));
                }
            }
        }
        for item in recheck {
            match self.stands_alone(item) {
                true => kept.parentless.insert(item),
                false => kept.parentless.remove(&item),
            };
        }
    }

    /// The works among `live` that wait for items none of which is going on, each with why each of those is not. Only
    /// they and what they depend on are read, so that the call costs by the works that have not ended.
    pub(crate) fn not_going_on(&self, live: impl Iterator<Item = WorkNumber>) -> BTreeMap<WorkNumber, Vec<NotGoingOn>> {
        let mut read: BTreeSet<WorkNumber> = live.collect();
        let waited: Vec<WorkNumber> = (read.iter())
            .filter_map(|number| self.works.get(number))
            .flat_map(|held| &held.item.depends_on)
            .filter_map(|item| self.of_item.get(item).copied())
            .filter(|number| self.works.is_unsettled(number))
            .collect();
        read.extend(waited);
        let held = (read.iter())
            // A settled work waits for nothing.
            .filter_map(|number| self.works.read_going(*number))
            .filter(|_| self.fault().is_none());
        let mut stood = self.stood.borrow_mut();
        let reader = self.reader_of(&mut stood, held);
        (reader.not_going_on.into_iter())
            .filter_map(|(number, items)| Some((number, items?)))
            .collect()
    }

    /// The works read for the planner, by how each work stood as these keep it, which are brought up to the works as
    /// the driver holds them now, with what each waits for that is not going on.
    fn reader<'a>(&'a self, stood: &'a mut BTreeMap<WorkNumber, Stood>) -> Reader<'a> {
        let every = (self.works.every_numbered())
            .filter(|_| self.fault().is_none())
            .filter_map(|(number, _)| self.whole(*number));
        self.reader_of(stood, every)
    }

    /// The [`Driver::reader`] of these works alone.
    fn reader_of<'a>(
        &'a self,
        stood: &'a mut BTreeMap<WorkNumber, Stood>,
        of: impl Iterator<Item = &'a Held>,
    ) -> Reader<'a> {
        let of: Vec<&Held> = of.collect();
        for held in &of {
            let (number, kept) = (held.head.number, held.kept());
            if stood.get(&number).is_none_or(|stood| stood.revision != held.revision) {
                let held_since = held.fault_hold().map(|hold| hold.since);
                let now = Stood::of(held.revision, &kept, stood.remove(&number), held_since);
                stood.insert(number, now);
            }
        }
        let works: BTreeMap<WorkNumber, Kept<'_>> = (of.into_iter())
            .map(|held| (held.head.number, held.kept().with_accounts(&self.accounts)))
            .collect();
        // What a work depends on that is settled has ended, and is not read.
        let skipped = (works.values())
            .flat_map(|kept| &kept.item.depends_on)
            .filter(|item| {
                (self.of_item.get(item))
                    .is_some_and(|number| !works.contains_key(number) && !self.works.is_unsettled(number))
            })
            .copied()
            .collect();
        let mut reader = Reader {
            of_item: works
                .values()
                .map(|kept| (kept.item.number, kept.head.number))
                .collect(),
            works,
            stood,
            skipped,
            skipped_at: BTreeMap::new(),
            not_going_on: BTreeMap::new(),
            since: BTreeMap::new(),
        };
        // In the order of what each depends on, so that an item a work waits for is read before the work.
        for number in reader.dependencies_first() {
            let not_going_on = reader.not_going_on_of(number);
            reader.not_going_on.insert(number, not_going_on);
        }
        reader
    }

    /// Every line for the planner ([`Driver::attention`]), by how each work stood as these keep it, which are brought
    /// up to the works as the driver holds them now.
    fn attention_by(
        &self,
        stood: &mut BTreeMap<WorkNumber, Stood>,
        kept: Option<Option<Time>>,
    ) -> Result<Vec<Line>, Fault> {
        if let Some(fault) = self.fault() {
            return Err(fault.clone());
        }
        // Where what was kept of the settled works gives their lines, only the works not settled are read, and what
        // they depend on.
        let mut reader = match kept {
            None => self.reader(stood),
            Some(_) => {
                let waited = (self.works.unsettled())
                    .flat_map(|held| &held.item.depends_on)
                    .filter_map(|item| self.of_item.get(item).copied())
                    .filter(|number| self.works.is_unsettled(number));
                let read: BTreeSet<WorkNumber> = (self.works.unsettled_numbered())
                    .map(|(number, _)| *number)
                    .chain(waited)
                    .collect();
                let mut reader = self.reader_of(stood, read.iter().filter_map(|number| self.works.read_going(*number)));
                let settled = self.settled_lines.borrow();
                reader.skipped_at = (reader.skipped.iter())
                    .filter_map(|item| Some((*item, *settled.ended_at.get(self.of_item.get(item)?)?)))
                    .collect();
                reader
            }
        };
        let reds = (self.red_main().into_iter()).map(|red| {
            let runs: BTreeSet<u64> = red.runs.values().copied().collect();
            let runs = (runs.into_iter())
                .map(|run| self.run_said(Some(&red.project), &run.to_string()))
                .collect();
            (
                0,
                Line {
                    heed: Heed::MainRed {
                        project: red.project,
                        tests: red.tests,
                        checks: red.checks,
                        workflows: red.workflows,
                        works: red.waiting,
                        nightly: red.nightly,
                        runs,
                    },
                    since: red.since,
                },
            )
        });
        let unknown = (self.nightly_unknown().into_iter())
            .filter(Unknown::is_for_the_planner)
            .map(|unknown| {
                (
                    0,
                    Line {
                        heed: Heed::NightlyUnknown {
                            project: unknown.project,
                            workflow: unknown.workflow,
                            reason: unknown.reason,
                        },
                        since: unknown.since,
                    },
                )
            });
        let observed = (self.store.open_engine_observations().map_err(Fault::Store)?.into_iter()).map(|observation| {
            let line = Line {
                heed: Heed::Observed {
                    observation: observation.number,
                    title: observation.title,
                    work: observation.engine_work,
                },
                since: observation.kept,
            };
            (2, line)
        });
        let mut lines: Vec<(u8, Line)> = (reds)
            .chain(unknown)
            .chain(reader.shared(self.outage()))
            .chain(observed)
            .collect();
        let numbers: Vec<WorkNumber> = (reader.works.keys().copied())
            .filter(|number| kept.is_none() || self.works.is_unsettled(number))
            .collect();
        for number in &numbers {
            if let Some(line) = reader.line(*number) {
                lines.push(line);
            }
        }
        if let Some(from) = kept {
            let settled = self.settled_lines.borrow();
            lines.extend(settled.other.values().cloned());
            if let Some(from) = from {
                let ended = settled.ended.range((from, WorkNumber(0))..);
                lines.extend(ended.map(|(&(since, work), &end)| {
                    let heed = Heed::Ended { work, end };
                    (4, Line { heed, since })
                }));
            }
        }
        lines.sort_by_key(|(rank, line)| (*rank, line.since, work_of(&line.heed)));
        Ok(lines.into_iter().map(|(_, line)| line).collect())
    }
}

/// What is kept of the settled works and of the items at a root, brought up as works change.
#[derive(Default)]
pub(crate) struct Settled {
    /// The place in the works' changes up to which they have been taken in.
    seen: u64,
    /// The settled works that ended, in the order of when and of their numbers, each with how it ended.
    ended: BTreeMap<(Time, WorkNumber), End>,
    ended_at: BTreeMap<WorkNumber, Time>,
    /// The lines of the settled works that stand otherwise, each with how pressing it is.
    other: BTreeMap<WorkNumber, (u8, Line)>,
    /// What of each work says which items stand at a root, as it was taken in.
    depends: BTreeMap<WorkNumber, Taken>,
    /// The items that stand at a root with no parent.
    parentless: BTreeSet<ItemNumber>,
}

/// The item of a work, what it depended on and whether it had ended.
struct Taken {
    item: ItemNumber,
    depends_on: Vec<ItemNumber>,
    ended: bool,
}

/// Whether the work has ended: one at a fault has not.
fn has_ended(held: &Brief) -> bool {
    matches!(held.standing, crate::Standing::Ended(_))
}

/// How a work stands, and since when where a read asked, as worked out of the work as the driver held it at this
/// revision ([`Driver::revision`]): kept from one read to the next, and used while the work has that revision.
#[derive(Debug)]
pub(crate) struct Stood {
    revision: u64,
    /// The version of its flow the work was on; none where it was on none kept.
    version: Option<String>,
    standing: Standing,
    /// Since when it stood as it did when a read last asked, where one asked while the work was on this version.
    began: Option<Began>,
}

/// Since when a work had stood as it did, as a read asked it. Records are only added to, so this stays true of the
/// moments the work had then, while the work is on the version it was on.
#[derive(Debug)]
struct Began {
    /// How many moments the work had.
    moments: usize,
    /// How it stood after the last of them.
    standing: Standing,
    /// The place, among its moments, of the one from which it had stood so without a break; none where it had none.
    from: Option<usize>,
}

impl Stood {
    /// How the work stands as it is held at this revision. `before` is what was kept of it: since when it stood as it
    /// did is taken from there, but not across versions, since every moment of a work is read by the version it is on.
    fn of(revision: u64, kept: &Kept<'_>, before: Option<Stood>, held_since: Option<Time>) -> Stood {
        let version = kept.on.version();
        Stood {
            revision,
            version: version.map(str::to_string),
            standing: match held_since {
                Some(since) => Standing::HeldAtFault { since },
                None => Standing::of(kept, None),
            },
            began: (before.filter(|before| before.version.as_deref() == version)).and_then(|before| before.began),
        }
    }

    /// The moment from which the work has stood as it does without a break. Only the moments added since a read last
    /// asked are decided, the latest first, and no further back than the work has stood so.
    fn began<'a>(&mut self, kept: &Kept<'a>) -> Option<&'a Moment> {
        let moments = &kept.work.moments;
        let count = moments.len();
        let stood_otherwise = |place: &usize| Standing::of(kept, Some(moments[*place].from)) != self.standing;
        let from = match &self.began {
            Some(began) if began.moments == count && began.standing == self.standing => began.from,
            // How the work stood after the moments it had then is how it stood before the next one.
            Some(began) if began.moments < count => {
                let then = match began.standing == self.standing {
                    true => began.from,
                    false => Some(began.moments),
                };
                ((began.moments + 1..count).rev()).find(stood_otherwise).or(then)
            }
            _ => {
                let first = (count > 0).then_some(0);
                (0..count).rev().find(stood_otherwise).or(first)
            }
        };
        self.began = Some(Began {
            moments: count,
            standing: self.standing.clone(),
            from,
        });
        from.map(|from| &moments[from])
    }
}

#[cfg(test)]
thread_local! {
    /// How many times it was worked out on this thread how a work stands, or stood at a moment ([`Standing::of`]), and
    /// since when a work has stood so ([`Reader::since`]): what a test of what a read costs reads.
    pub(crate) static DECIDED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static SINCE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How a work stands, as far as the planner is concerned, and what tells one such standing from the next of the same
/// kind.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Standing {
    Fault(RecordFault),
    HeldAtFault {
        since: Time,
    },
    Ended(End),
    /// It waits on the owner, for each of these, by their keys.
    Owner {
        keys: Vec<String>,
    },
    /// It waits at the cell for the items its item depends on, and for nothing else.
    Items {
        at: CellId,
    },
    /// It waits for the overseer to write these blocks, whatever else it waits for, the items it depends on among
    /// it: the step the work stands for is the overseer's to do, once the rest it waits for has come.
    Overseer {
        blocks: Vec<String>,
    },
    /// The engine paused it, by the pause at this place, as after a round that failed: a person lets it on.
    Paused {
        at: Seq,
    },
    /// Its item is on hold, by its own hold or by the holds of every item of its project that depends on it: whoever
    /// keeps the items lets it go on.
    OnHold,
    /// The running scope holds it back: it goes on for the planner, and an item of another project that waits for it
    /// is told it is not going on.
    Out,
    /// It is stalled, and nothing pauses it: no cell will write what it waits for, and it rests until someone writes
    /// what runs a cell.
    Still,
    /// It goes on: a round is under way or about to begin, or it waits for what the engine or a cell will give.
    Going,
}

impl Standing {
    /// How the work stands on its records, as they stand or as they stood before a moment's place, read through the
    /// index kept of them with no copy. What holds every work at once is its own line, and is not read here.
    fn of(kept: &Kept<'_>, before: Option<Seq>) -> Standing {
        let records = &kept.work.records;
        #[cfg(test)]
        DECIDED.with(|decided| decided.set(decided.get() + 1));
        // A work no flow decides now ended on a version that is not installed, and is read so at every moment the
        // installed flow could be asked of.
        let decision = match kept.on.end() {
            Some(end) => Decision::Ended(end),
            None => decide_before(&kept.flow.flow, records, Room::FREE, before),
        };
        let waits = owner::waits(kept, records, before, &decision, None, Shared::default());
        if !waits.is_empty() {
            return Standing::Owner {
                keys: waits.into_iter().map(|wait| wait.key).collect(),
            };
        }
        // The engine's pause of the work holds it, which a person lets on; no other pause holds a work
        // ([`decide::records::Pause::counts`]).
        let alone = decide::pause_before(records, before);
        let paused = || match alone {
            Some(pause) => Standing::Paused { at: pause.at },
            None => Standing::Going,
        };
        match decision {
            Decision::Fault(fault) => Standing::Fault(fault),
            Decision::Ended(end) => Standing::Ended(end),
            Decision::Paused { .. } => paused(),
            // A run at rest holds its next round while the work is paused, as the pages show it; one its item's hold or
            // the running scope holds back stands as a work they stop does.
            Decision::GoOn { .. } if alone.is_some() => paused(),
            Decision::GoOn { run, .. }
                if let Some(value) = decide::stopped_before(&kept.flow.flow, records, run, before) =>
            {
                held_back(&value)
            }
            // A work its item's hold holds back stands on hold while it waits for the items or the overseer as well:
            // the walk reaches what it waits for before the hold, which holds its rounds alone, and a held work
            // standing still is what its hold means, no stall and no step to do. One outside the running scope still
            // waits so.
            Decision::Wait { on, .. }
                if (waits_for_the_overseer(&on) || (!on.is_empty() && on.iter().all(on_items)))
                    && decide::stop_value_before(&kept.flow.flow, records, before).as_deref()
                        == Some(crate::ON_HOLD) =>
            {
                Standing::OnHold
            }
            // What waits for the overseer, whatever else it waits for, is the overseer's, which the page says of it as
            // well (`waits_for_the_overseer`); what waits for items alone is read as waiting for items, so that the
            // items not going on are told.
            Decision::Wait { on, .. } if waits_for_the_overseer(&on) => Standing::Overseer {
                blocks: on.iter().filter_map(overseer_block).collect(),
            },
            Decision::Wait { at, on } if !on.is_empty() && on.iter().all(on_items) => Standing::Items { at },
            // A stalled work that its own pause holds is the pauser's to let on; one its item's hold or the running
            // scope holds back stands as a work they stop does, for it is started only once its item runs.
            Decision::Stalled { .. } if alone.is_some() => paused(),
            Decision::Stalled { .. } => match decide::stop_value_before(&kept.flow.flow, records, before) {
                Some(value) => held_back(&value),
                None => Standing::Still,
            },
            // A work its item's hold or the running scope holds back waits on no person: the owner and the architect
            // keep the holds and the scope with the items, and the work's open questions are waits of their own. One out
            // of the scope gives no line of its own.
            Decision::Stopped { value, .. } => held_back(&value),
            Decision::Wait { .. }
            | Decision::Busy { .. }
            | Decision::Run { .. }
            | Decision::GoOn { .. }
            | Decision::Hurry { .. }
            | Decision::Abandon { .. } => Standing::Going,
        }
    }
}

/// How a work stands that its item's hold or the running scope holds back, by the value of the datum that holds it
/// ([`crate::RUNNING`]): on hold, or out of the scope.
fn held_back(value: &str) -> Standing {
    match value == crate::ON_HOLD {
        true => Standing::OnHold,
        false => Standing::Out,
    }
}

/// Whether the work is stalled as the planner's lines read it ([`Heed::Stalled`]): no cell will write what it waits
/// for, it waits on no one, and no pause of its own holds it.
pub(crate) fn still(kept: &Kept<'_>) -> bool {
    Standing::of(kept, None) == Standing::Still
}

/// Whether what the work waits for is the items its item depends on, which only they can give by merging.
pub fn on_items(waited: &Waited) -> bool {
    match waited {
        Waited::Precondition { by, .. } => {
            !by.is_empty()
                && (by.iter()).all(|maker| matches!(maker, Maker::Outside { source } if source == DEPENDENCIES))
        }
        Waited::Halt { .. }
        | Waited::Exchange { .. }
        | Waited::Limit { .. }
        | Waited::Calls { .. }
        | Waited::Left { .. }
        | Waited::Slot
        | Waited::Turn(_)
        | Waited::Answer { .. }
        | Waited::Outside { .. }
        | Waited::New { .. }
        | Waited::First { .. }
        | Waited::Gathering { .. } => false,
    }
}

/// Whether what the work waits for is a block the overseer writes, the source outside the engine that stands for a step
/// done by hand: one of the makers of the precondition is that source, as the page names it among the givers of what
/// the work waits for.
fn on_overseer(waited: &Waited) -> bool {
    match waited {
        Waited::Precondition { by, .. } => {
            (by.iter()).any(|maker| matches!(maker, Maker::Outside { source } if source == work::OVERSEER))
        }
        Waited::Halt { .. }
        | Waited::Exchange { .. }
        | Waited::Limit { .. }
        | Waited::Calls { .. }
        | Waited::Left { .. }
        | Waited::Slot
        | Waited::Turn(_)
        | Waited::Answer { .. }
        | Waited::Outside { .. }
        | Waited::New { .. }
        | Waited::First { .. }
        | Waited::Gathering { .. } => false,
    }
}

/// Whether a work with these waits is the overseer's whatever else it waits for: one of them is a precondition the
/// overseer writes, and none is made by the owner, whose wait comes first ([`crate::owner`]). The page says it the same
/// way, naming the overseer among the givers of what the work waits for.
pub fn waits_for_the_overseer(on: &[Waited]) -> bool {
    let owners = |waited: &Waited| matches!(waited, Waited::Precondition { by, .. } if by.contains(&Maker::Owner));
    on.iter().any(on_overseer) && !on.iter().any(owners)
}

/// The name of what a wait on the overseer waits for: the block of the key, or the named test.
fn overseer_block(waited: &Waited) -> Option<String> {
    if !on_overseer(waited) {
        return None;
    }
    match waited {
        Waited::Precondition {
            on: Condition::Is { block, .. },
            ..
        } => Some(block.to_string()),
        Waited::Precondition {
            on: Condition::Test(name),
            ..
        } => Some(format!("test {name}")),
        _ => None,
    }
}

/// The work the line is of; for the wait every work shares, the work whose round began it; none for a red main and a
/// nightly workflow not known to be well.
fn work_of(heed: &Heed) -> Option<WorkNumber> {
    match heed {
        Heed::MainRed { .. } | Heed::NightlyUnknown { .. } => None,
        Heed::Agents { outage } => Some(outage.work),
        Heed::Observed { work, .. } => *work,
        Heed::Fault { work }
        | Heed::ForAPerson { work }
        | Heed::Stalled { work }
        | Heed::ForTheOverseer { work, .. }
        | Heed::ItemsNotGoingOn { work, .. }
        | Heed::Ended { work, .. } => Some(*work),
    }
}

/// The works as one reading reads them.
struct Reader<'a> {
    works: BTreeMap<WorkNumber, Kept<'a>>,
    of_item: BTreeMap<ItemNumber, WorkNumber>,
    /// How each work stands, and since when where a read asked.
    stood: &'a mut BTreeMap<WorkNumber, Stood>,
    /// The settled items the works read depend on, which are not read, and when each ended.
    skipped: BTreeSet<ItemNumber>,
    skipped_at: BTreeMap<ItemNumber, Time>,
    /// For each work, the items it waits for where none of them is going on.
    not_going_on: BTreeMap<WorkNumber, Option<Vec<NotGoingOn>>>,
    /// Since when each work asked of so far has stood as it does ([`Reader::since`]): a work that several others wait
    /// for, each by several ways, is read once.
    since: BTreeMap<WorkNumber, Time>,
}

impl Reader<'_> {
    /// How the work stands.
    fn standing(&self, number: WorkNumber) -> &Standing {
        &self.stood[&number].standing
    }

    /// The line of the wait every work shares, the most pressing, where one stands.
    fn shared(&self, outage: Option<Outage>) -> Option<(u8, Line)> {
        let outage = outage?;
        let since = outage.since;
        Some((
            0,
            Line {
                heed: Heed::Agents { outage },
                since,
            },
        ))
    }

    /// The work's line with how pressing it is, where it has one: it stands for the planner.
    fn line(&mut self, number: WorkNumber) -> Option<(u8, Line)> {
        let (rank, heed) = match self.standing(number) {
            Standing::Fault(_) | Standing::HeldAtFault { .. } => (1, Heed::Fault { work: number }),
            Standing::Still => (1, Heed::Stalled { work: number }),
            Standing::Owner { .. } => (2, Heed::ForAPerson { work: number }),
            Standing::Overseer { blocks } => {
                let blocks = blocks.clone();
                let items = self.items_waited_for(number);
                (
                    2,
                    Heed::ForTheOverseer {
                        work: number,
                        blocks,
                        items,
                    },
                )
            }
            Standing::Items { .. } => {
                let items = self.not_going_on[&number].clone()?;
                (3, Heed::ItemsNotGoingOn { work: number, items })
            }
            Standing::Ended(end) => (
                4,
                Heed::Ended {
                    work: number,
                    end: *end,
                },
            ),
            // The engine's pause of a work waits on a person, who is told of it as a wait on them; a hold is the choice
            // of whoever keeps the items, which they review as a whole.
            Standing::Paused { .. } | Standing::OnHold | Standing::Out | Standing::Going => return None,
        };
        Some((
            rank,
            Line {
                heed,
                since: self.since(number),
            },
        ))
    }

    /// Since when the work has stood as it does; for a work that waits for items none of which is going on, since the
    /// latest of that, of the times the items it waits for stopped going on, and of the times those it waited for
    /// ended: it did not stand so before the last of them ended.
    fn since(&mut self, number: WorkNumber) -> Time {
        if let Some(since) = self.since.get(&number) {
            return *since;
        }
        #[cfg(test)]
        SINCE.with(|since| since.set(since.get() + 1));
        let mut since = self.stood_from(number);
        for on in self.rests_on(number) {
            since = since.max(self.since(on));
        }
        // An item outside the running scope stops one that runs, from when the one left the scope or the other came to
        // run, whichever is later: neither need stand otherwise for it.
        if let Some(Some(items)) = self.not_going_on.get(&number) {
            for item in items.iter().filter(|item| item.why == Stuck::OutOfScope) {
                since = since
                    .max(self.scope_since(number))
                    .max(self.scope_since(self.of_item[&item.item]));
            }
        }
        if matches!(self.not_going_on.get(&number), Some(Some(_))) {
            let ended = (self.works[&number].item.depends_on.iter()).filter_map(|item| self.skipped_at.get(item));
            since = ended.fold(since, |since, at| since.max(*at));
        }
        self.since.insert(number, since);
        since
    }

    /// Since when the work's item has run, or been held back by its item's hold or the running scope, as it is now.
    fn scope_since(&self, number: WorkNumber) -> Time {
        let kept = &self.works[&number];
        let at = decide::stop_value_since(&kept.flow.flow, &kept.work.records).and_then(|at| kept.work.time_of(at));
        // default: a work whose running was never written has run since it was added.
        at.unwrap_or(kept.head.added)
    }

    /// The works the work has stood as it does no longer than: for a work that waits for items none of which is going
    /// on, those of the items it waits for and of those it waited for that ended.
    fn rests_on(&self, number: WorkNumber) -> Vec<WorkNumber> {
        match self.not_going_on.get(&number) {
            Some(Some(items)) => (items.iter().map(|item| self.of_item[&item.item]))
                .chain(self.ended_waited_for(number))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The works of the items the work's item depends on that ended, which it waits for no more.
    fn ended_waited_for(&self, number: WorkNumber) -> impl Iterator<Item = WorkNumber> + '_ {
        (self.works[&number].item.depends_on.iter())
            .filter_map(|item| self.of_item.get(item).copied())
            .filter(|on| matches!(self.standing(*on), Standing::Ended(_)))
    }

    /// The items the work's item depends on whose works have not ended, which it still waits for; an item with no work
    /// is waited for no more, as for an item that waits for it.
    fn items_waited_for(&self, number: WorkNumber) -> Vec<ItemNumber> {
        (self.works[&number].item.depends_on.iter())
            .filter(|item| {
                self.of_item
                    .get(*item)
                    .is_some_and(|on| !matches!(self.standing(*on), Standing::Ended(_)))
            })
            .copied()
            .collect()
    }

    /// When the work came to stand as it does: for a work that ended, the time of the entry its records end at, its
    /// merge's finish or its cancel; for any other, or one whose records place no end, the first moment from which it
    /// has stood so without a break. A work that ended is not decided again moment by moment, which would be a decision
    /// for every work that ever ended.
    fn stood_from(&mut self, number: WorkNumber) -> Time {
        let kept = self.works[&number];
        let ended = match self.standing(number) {
            Standing::HeldAtFault { since } => return *since,
            Standing::Ended(end) => owner::ended_at(&kept.work.records, *end).and_then(|at| kept.work.time_of(at)),
            _ => None,
        };
        // default: a work that has not ended has stood so since the moment it began to, and with no moment since it was
        // added.
        ended.unwrap_or_else(|| {
            let began = (self.stood.get_mut(&number)).and_then(|stood| stood.began(&kept));
            stood_since(began, &kept)
        })
    }

    /// The works in an order in which a work comes after the work of each item its item depends on: an item depends on
    /// items of higher numbers as well as lower, as an item comes to stand under the items that wait for it. The items
    /// are visited in the order of their numbers, each after what it depends on; no item depends on itself through
    /// others, so that each is visited once.
    fn dependencies_first(&self) -> Vec<WorkNumber> {
        let mut order = Vec::with_capacity(self.works.len());
        let mut visited = BTreeSet::new();
        for start in self.of_item.keys() {
            // Each item is put on the stack to be left after what it depends on is, and again to be put in the order.
            let mut stack = vec![(*start, false)];
            while let Some((item, leaving)) = stack.pop() {
                let Some(work) = self.of_item.get(&item) else {
                    continue;
                };
                if leaving {
                    order.push(*work);
                    continue;
                }
                if !visited.insert(item) {
                    continue;
                }
                stack.push((item, true));
                stack.extend(
                    (self.works[work].item.depends_on.iter())
                        .filter(|on| !visited.contains(on))
                        .map(|on| (*on, false)),
                );
            }
        }
        order
    }

    /// Whether the work's item runs, as its work was written.
    fn runs(&self, number: WorkNumber) -> bool {
        let kept = &self.works[&number];
        decide::stop_value(&kept.flow.flow, &kept.work.records).is_none()
    }

    /// Whether the running scope holds the work back: it is outside it, and stands in no queue to check and merge.
    fn outside_scope(&self, number: WorkNumber) -> bool {
        let kept = &self.works[&number];
        decide::stop_value(&kept.flow.flow, &kept.work.records).as_deref() == Some(crate::OUT)
            && !decide::queued_as_stopped(&kept.flow.flow, &kept.work.records)
    }

    /// The items the work waits for, where it waits for items and none of them is going on. An item waited for is read
    /// before the work ([`Reader::dependencies_first`]).
    fn not_going_on_of(&self, number: WorkNumber) -> Option<Vec<NotGoingOn>> {
        if !matches!(self.standing(number), Standing::Items { .. }) {
            return None;
        }
        let mut items = Vec::new();
        for item in &self.works[&number].item.depends_on {
            let Some(on) = self.of_item.get(item) else {
                match self.skipped.contains(item) {
                    true => continue,
                    false => return None,
                }
            };
            // An item outside the running scope is waited for without end by one that runs: the engine brings it in
            // only as its own project is opened. One finishing in its queue goes on.
            let out = self.runs(number) && self.outside_scope(*on);
            let why = match self.standing(*on) {
                Standing::Items { .. } | Standing::Out if out => Stuck::OutOfScope,
                // A cancelled item is waited for no more than a merged one.
                Standing::Ended(_) => continue,
                Standing::Fault(_) | Standing::HeldAtFault { .. } => Stuck::Fault,
                Standing::Owner { .. } => Stuck::ForAPerson,
                Standing::Still => Stuck::Stalled,
                Standing::Paused { .. } => Stuck::Paused,
                Standing::OnHold => Stuck::OnHold,
                Standing::Items { .. } => {
                    self.not_going_on.get(on)?.as_ref()?;
                    Stuck::ItemsNotGoingOn
                }
                // The overseer is told of its own wait by a line of its own, which the work above does not repeat.
                Standing::Out | Standing::Going | Standing::Overseer { .. } => return None,
            };
            items.push(NotGoingOn { item: *item, why });
        }
        // Waiting for items that have all ended, the work is about to be told so.
        (!items.is_empty()).then_some(items)
    }
}

/// When a work came to stand as it does, by the moment its standing began at: where the work has no moment, nothing has
/// happened to it since it was added, and it has stood so since then.
fn stood_since(began: Option<&Moment>, kept: &Kept<'_>) -> Time {
    // default: a work with no moment of its standing has stood so since it was added.
    began.map_or(kept.head.added, |moment| moment.at)
}

#[cfg(test)]
mod tests {
    use decide::{Outsider, Pauser};
    use engine::Event;
    use flow::{Compiled, Has, Source, compile};
    use store::{First, Item, WorkHead};
    use work::Work;

    use super::*;
    use crate::On;

    /// A flow of one writer, the cell of this id, that waits for the items its item depends on.
    fn flow(cell: &str) -> Compiled {
        let text = format!(
            r#"
            name = "small"
            order = ["{cell}", "merge"]
            [limits]
            runs = 2
            returns = 2
            calls = 3
            leaves = 3
            "#
        );
        let write = r#"
            title = "Write"
            kind = "agent"
            line = "main"
            task = "Write the text."
            requires = { deps = "merged" }
            watches = ["request"]
            outputs = ["text"]

            [kinds]
            request = "last_and_latest"
        "#;
        let merge = r#"
            title = "Merge"
            kind = "engine"
            act = "merge"
            watches = ["text"]
            outputs = ["merged"]
        "#;
        let source = Source {
            flow: text,
            cells: [(cell, write), ("merge", merge)]
                .iter()
                .map(|(id, text)| (id.to_string(), text.to_string()))
                .collect(),
            files: test_support::texts(&[
                (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
                (
                    &flow::act_file("merge"),
                    include_str!("../../../flow/agents/acts/merge.toml"),
                ),
                ("lines/main.toml", ""),
                ("blocks/request.toml", "from = \"owner\"\n"),
                (
                    "blocks/deps.toml",
                    "values = [\"waiting\", \"merged\"]\nfrom = \"dependencies\"\n",
                ),
                ("blocks/text.toml", ""),
                ("blocks/merged.toml", "shown = true\n"),
            ]),
        };
        let has = Has {
            sources: [DEPENDENCIES.to_string()].into(),
            acts: ["merge".to_string()].into(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    /// A flow of one cell, the merge, which runs on a block people write and nothing else.
    fn flow_of_a_last_cell() -> Compiled {
        let text = r#"
            name = "small"
            order = ["merge"]
            [limits]
            runs = 2
            returns = 2
            calls = 3
            leaves = 3
        "#;
        let merge = r#"
            title = "Merge"
            kind = "engine"
            act = "merge"
            watches = ["request"]
            outputs = ["merged"]
        "#;
        let source = Source {
            flow: text.to_string(),
            cells: [("merge".to_string(), merge.to_string())].into(),
            files: test_support::texts(&[
                (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
                (
                    &flow::act_file("merge"),
                    include_str!("../../../flow/agents/acts/merge.toml"),
                ),
                ("lines/main.toml", ""),
                ("blocks/request.toml", "from = \"owner\"\n"),
                ("blocks/merged.toml", "shown = true\n"),
            ]),
        };
        let has = Has {
            acts: ["merge".to_string()].into(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    /// What is read of the work, held on this flow as the version installed.
    fn read<T>(flow: &Compiled, work: &Work, read: impl FnOnce(&Kept<'_>) -> T) -> T {
        read_added(flow, work, Time(0), read)
    }

    /// As [`read`], the work having been added at this time.
    fn read_added<T>(flow: &Compiled, work: &Work, added: Time, read: impl FnOnce(&Kept<'_>) -> T) -> T {
        let head = WorkHead {
            number: WorkNumber(1),
            item: ItemNumber(1),
            flow: "small".to_string(),
            added,
        };
        let first = First {
            title: "Greet".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let item = Item::new(ItemNumber(1), Time(0), first, Vec::new());
        read(&Kept {
            head: &head,
            item: &item,
            flow,
            on: &On::installed_flow(flow),
            accounts: None,
            passed: &[],
            work,
        })
    }

    /// Someone writes the block of the work, a second after the last thing happened.
    fn writes(flow: &Compiled, work: &mut Work, block: &str, by: Outsider, value: Option<&str>) {
        let now = Time(work.moments.last().map_or(0, |last| last.at.0) + 1_000);
        let event = Event::Wrote {
            block: block.into(),
            by,
            content: format!("The {block}."),
            matters: true,
            value: value.map(str::to_string),
        };
        engine::handle(flow, work, now.into(), event).expect("the write is taken");
    }

    // A work at its last cell, which nothing new runs, waits for a new version of the block that runs it, which the owner
    // writes: it stands on the owner, in the one list of what waits on them, and not as a work that goes on, which no
    // line of the planner's list would say needs anyone. Fails where it stands as going.
    #[test]
    fn a_work_at_its_last_cell_waiting_for_a_block_the_owner_writes_stands_on_the_owner() {
        let flow = flow_of_a_last_cell();
        let work = Work::default();
        let standing = read(&flow, &work, |of| Standing::of(of, None));
        assert_eq!(
            standing,
            Standing::Owner {
                keys: vec!["write-request".to_string()],
            }
        );
    }

    // A work with no moment at all has stood as it does since it was added, and not since the start of 1970. Fails where
    // the time of its adding is not the one given. Times are milliseconds; nothing is run.
    #[test]
    fn a_work_with_no_moment_has_stood_so_since_it_was_added() {
        let flow = flow("write");
        let work = Work::default();
        let since = read_added(&flow, &work, Time(7_000), |of| {
            let mut stood = Stood::of(1, of, None, None);
            let began = stood.began(of);
            assert!(began.is_none(), "a work with no moment has none to begin at");
            stood_since(began, of)
        });
        assert_eq!(since, Time(7_000));
    }

    // Since when a work has stood as it does is kept with the version of its flow it was read by, and dropped for
    // another: every moment of a work is read by the version it is on. Here the other version has the cell the work
    // waits at under another id, so that what was kept says the work stood otherwise until it was read by that version.
    // Fails where what was kept on one version is used on another: the work then reads as having waited only since its
    // latest moment, not since its first. Times are milliseconds; nothing is run.
    #[test]
    fn since_when_a_work_has_stood_so_is_kept_for_the_version_it_was_read_by_alone() {
        let (flow, other) = (flow("write"), flow("draft"));
        let mut work = Work::default();
        writes(&flow, &mut work, "deps", Outsider::Outside, Some("waiting"));
        writes(&flow, &mut work, "request", Outsider::Person, None);
        let since = |flow: &Compiled, work: &Work, kept: Option<Stood>| {
            read(flow, work, |of| {
                let mut stood = Stood::of(1, of, kept, None);
                let began = stood.began(of).map(|moment| moment.at);
                (stood, began)
            })
        };
        let (kept, began) = since(&flow, &work, None);
        assert_eq!(kept.standing, Standing::Items { at: "write".into() });
        assert_eq!(began, Some(Time(1_000)));
        writes(&flow, &mut work, "request", Outsider::Person, None);
        let (again, began) = since(&flow, &work, Some(kept));
        assert_eq!(began, Some(Time(1_000)), "it has waited since the first moment");
        writes(&flow, &mut work, "request", Outsider::Person, None);
        let (on_other, began) = since(&other, &work, Some(again));
        assert_eq!(on_other.standing, Standing::Items { at: "draft".into() });
        assert_eq!(
            began,
            Some(Time(1_000)),
            "the version it is on reads it so from the first moment"
        );
    }

    // A work that stood otherwise at a moment between two readings has stood as it does only since that broke off, and
    // one that did not has stood so since it was read to, however many moments came between. Here it waits for its
    // items throughout, and the engine pauses it, which the owner is to lift, and it is let on again. Fails where a
    // moment between two readings is not read, or where the moments read before are. Times are milliseconds; nothing is
    // run.
    #[test]
    fn since_when_a_work_has_stood_so_reads_the_moments_since_the_last_reading_and_no_others() {
        let flow = flow("write");
        let mut work = Work::default();
        let mut stood: Option<Stood> = None;
        // Since when the work has stood so, and how many standings were decided for it.
        let mut began = |work: &Work| {
            read(&flow, work, |of| {
                DECIDED.with(|decided| decided.set(0));
                let mut now = Stood::of(1, of, stood.take(), None);
                let began = now.began(of).map(|moment| moment.at);
                stood = Some(now);
                (began, DECIDED.with(|decided| decided.get()))
            })
        };
        let paused = || Event::Paused {
            by: Pauser::Engine,
            why: None,
            waits_for: Vec::new(),
            batch: None,
        };
        writes(&flow, &mut work, "deps", Outsider::Outside, Some("waiting"));
        assert_eq!(
            began(&work),
            (Some(Time(1_000)), 2),
            "as it stands, and before its moment"
        );
        engine::handle(&flow, &mut work, Time(2_000).into(), paused()).expect("the pause is taken");
        engine::handle(&flow, &mut work, Time(3_000).into(), Event::Resumed).expect("it is let on");
        assert_eq!(
            began(&work),
            (Some(Time(3_000)), 2),
            "as it stands, and as it was paused"
        );
        for _ in 0..3 {
            writes(&flow, &mut work, "request", Outsider::Person, None);
        }
        assert_eq!(
            began(&work),
            (Some(Time(3_000)), 3),
            "as it stands, and after each of the moments between"
        );
        assert_eq!(
            began(&work),
            (Some(Time(3_000)), 1),
            "nothing came between: as it stands"
        );
        engine::handle(&flow, &mut work, Time(8_000).into(), paused()).expect("the pause is taken");
        assert_eq!(
            began(&work),
            (Some(Time(8_000)), 1),
            "it stood otherwise when last read"
        );
    }

    // A wait for the owner to let a cell go on is the owner's alone: it is a wait for neither the items the work's item
    // depends on nor the overseer, which would show it as one for them and keep the owner from being told.
    #[test]
    fn a_wait_for_the_owner_to_let_a_cell_go_on_is_a_wait_for_neither_the_items_nor_the_overseer() {
        let waits = [
            Waited::Limit {
                runs: 3,
                by: CellId::from("write"),
            },
            Waited::Calls { runs: 40 },
            Waited::Left {
                blocks: vec![decide::BlockId::from("waits")],
                runs: 3,
            },
        ];
        for waited in &waits {
            assert!(!on_items(waited), "{waited:?} is not a wait for items");
            assert!(!on_overseer(waited), "{waited:?} is not a wait for the overseer");
        }
    }
}
