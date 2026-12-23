//! The works the driver holds, and which of them are settled.
//!
//! A work is settled where it has ended, nothing of it is under way, and its time is kept: nothing more happens to it
//! but what someone else does to it. Every step and every read of the engine goes over the works that are not settled
//! ([`Works::unsettled`]); going over every work ([`Works::every`]) is said by name, and there is no iteration that
//! does not say which of the two it means, so that the loop's time does not grow with the works that have ended by
//! accident.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use store::WorkNumber;

use crate::{End, Held, Standing, outage};

/// The works the driver holds, by their numbers: a work is changed only through [`Works::get_mut`] and
/// [`Works::insert`], which note it and keep which works are settled.
#[derive(Default)]
pub(crate) struct Works {
    held: BTreeMap<WorkNumber, Held>,
    /// The works that are not settled.
    unsettled: BTreeSet<WorkNumber>,
    /// The works whose flow keeps a record of entries, settled ones included: an entry that must be kept is refused by
    /// a receiver that has ended.
    receivers: BTreeSet<WorkNumber>,
    /// The index of the works' items that where each item stands is read from.
    pub(crate) items: store::standing::Index,
    /// Those taken out to be changed since what holds every work at once was last caught up with them.
    pub(crate) changed: RefCell<BTreeSet<WorkNumber>>,
    /// The places of the works' latest changes, for readers that keep what they made of a work
    /// ([`Works::changed_since`]).
    changes: Log,
    /// The places of the latest times something more happened to each work ([`Works::grown_since`]).
    growth: Log,
    /// How many things had happened to each work when it was last looked at for [`Works::growth`].
    moments: BTreeMap<WorkNumber, usize>,
    /// How many works were gone over, for the tests of what a step costs.
    visited: Cell<u64>,
    pub(crate) limits: outage::Limits,
    /// What working out a wait every work shares reads of the works ([`Works::waiting_rounds`]).
    pub(crate) waits: outage::Waits,
    /// Rounds that the service answered while under way, kept until the driver restarts.
    pub(crate) answered: BTreeSet<(WorkNumber, decide::RunId, usize)>,
    sums: Sums,
}

/// What each work adds to the sums of its project, kept as the works change so that they are read without going over
/// every work.
#[derive(Default)]
struct Sums {
    /// Each work's project, how many readings of runs its records hold, and whether it merged.
    of_work: BTreeMap<WorkNumber, (Option<String>, usize, bool)>,
    readings: BTreeMap<Option<String>, usize>,
    total: usize,
    merged: BTreeMap<Option<String>, BTreeSet<WorkNumber>>,
    none: BTreeSet<WorkNumber>,
}

impl Sums {
    fn update(&mut self, held: &Held) {
        let number = held.head.number;
        let now = (
            held.item.project.clone(),
            held.work.timed.len(),
            held.standing == Standing::Ended(End::Merged),
        );
        if self.of_work.get(&number) == Some(&now) {
            return;
        }
        self.take(number);
        let (project, readings, merged) = &now;
        *self.readings.entry(project.clone()).or_default() += readings;
        self.total += readings;
        if *merged {
            self.merged.entry(project.clone()).or_default().insert(number);
        }
        self.of_work.insert(number, now);
    }

    fn take(&mut self, number: WorkNumber) {
        let Some((project, readings, merged)) = self.of_work.remove(&number) else {
            return;
        };
        if let Some(sum) = self.readings.get_mut(&project) {
            *sum -= readings;
        }
        self.total -= readings;
        if merged && let Some(works) = self.merged.get_mut(&project) {
            works.remove(&number);
        }
    }
}

/// The works by the place of the latest time each was noted, each once.
#[derive(Default)]
struct Log {
    latest: BTreeMap<WorkNumber, u64>,
    by_place: BTreeMap<u64, WorkNumber>,
    place: u64,
}

impl Log {
    fn note(&mut self, number: WorkNumber) {
        self.place += 1;
        if let Some(was) = self.latest.insert(number, self.place) {
            self.by_place.remove(&was);
        }
        self.by_place.insert(self.place, number);
    }

    /// The works noted after the place `after`.
    fn since(&self, after: u64) -> impl Iterator<Item = WorkNumber> + '_ {
        let noted = self
            .by_place
            .range((std::ops::Bound::Excluded(after), std::ops::Bound::Unbounded));
        noted.map(|(_, number)| *number)
    }
}

/// Notes the work as grown where more has happened to it than at the last look.
fn grow(held: &Held, moments: &mut BTreeMap<WorkNumber, usize>, growth: &mut Log) {
    let (number, now) = (held.head.number, held.work.moments.len());
    if moments.insert(number, now) != Some(now) {
        growth.note(number);
    }
}

/// A work taken out of the works to be changed: what is kept of it is brought up as it is dropped.
pub(crate) struct ChangedWork<'a> {
    pub(crate) held: &'a mut Held,
    unsettled: &'a mut BTreeSet<WorkNumber>,
    receivers: &'a mut BTreeSet<WorkNumber>,
    items: &'a mut store::standing::Index,
    limits: &'a mut outage::Limits,
    waits: &'a mut outage::Waits,
    moments: &'a mut BTreeMap<WorkNumber, usize>,
    growth: &'a mut Log,
    sums: &'a mut Sums,
    answered: &'a BTreeSet<(WorkNumber, decide::RunId, usize)>,
}

impl Drop for ChangedWork<'_> {
    fn drop(&mut self) {
        let number = self.held.head.number;
        self.limits.update(number, &mut self.held.rounds, self.answered);
        self.waits.update(number, &self.held.rounds);
        classify(self.held, self.unsettled, self.receivers);
        index(self.held, self.items);
        grow(self.held, self.moments, self.growth);
        self.sums.update(self.held);
    }
}

/// Whether nothing more happens to the work but what someone else does to it, and nothing of it waits for anyone.
fn settled(held: &Held) -> bool {
    let Standing::Ended(end) = held.standing else {
        return false;
    };
    engine::at_rest(&held.work)
        // The engine pauses an ended work only where letting go of what it held failed, which a person is asked about.
        && !(decide::engine_hold(&held.work.records))
            .is_some_and(|pause| decide::ended_at(end, &held.work.records).is_some_and(|at| pause.at > at))
        && !held.keeps_time()
        // Forks are asked of ended works too.
        && !held.has_call_in_flight(&BTreeMap::new())
}

fn index(held: &Held, items: &mut store::standing::Index) {
    items.keep(&held.item, matches!(held.standing, Standing::Ended(_)));
}

fn classify(held: &Held, unsettled: &mut BTreeSet<WorkNumber>, receivers: &mut BTreeSet<WorkNumber>) {
    let number = held.head.number;
    match settled(held) {
        true => unsettled.remove(&number),
        false => unsettled.insert(number),
    };
    match held.records_entries() {
        true => receivers.insert(number),
        false => receivers.remove(&number),
    };
}

impl std::ops::Index<&WorkNumber> for Works {
    type Output = Held;

    fn index(&self, number: &WorkNumber) -> &Held {
        &self.held[number]
    }
}

impl Works {
    pub(crate) fn get(&self, number: &WorkNumber) -> Option<&Held> {
        self.held.get(number)
    }

    pub(crate) fn contains_key(&self, number: &WorkNumber) -> bool {
        self.held.contains_key(number)
    }

    /// The highest number of a work held.
    pub(crate) fn last_number(&self) -> Option<WorkNumber> {
        self.held.keys().next_back().copied()
    }

    /// The work of this number, counted as one gone over, for the reads that must go over no settled work.
    pub(crate) fn read(&self, number: WorkNumber) -> Option<&Held> {
        self.visit();
        self.held.get(&number)
    }

    fn visit(&self) {
        self.visited.set(self.visited.get() + 1);
    }

    /// How many works have been gone over.
    pub(crate) fn visited(&self) -> u64 {
        self.visited.get()
    }

    /// Every work, settled ones included, in the order of their numbers. It costs as much as all the works ever added,
    /// so it is for what is asked seldom: what the loop answers often reads the unsettled works, or takes in the
    /// changed ones (decision `a-settled-work-is-read-again-only-when-it-changes`), which the counts of
    /// [`Works::visited`] hold it to.
    pub(crate) fn every(&self) -> impl Iterator<Item = &Held> + Clone {
        self.held.values().inspect(|_| self.visit())
    }

    /// [`Works::every`], each with its number.
    pub(crate) fn every_numbered(&self) -> impl Iterator<Item = (&WorkNumber, &Held)> + Clone {
        self.held.iter().inspect(|_| self.visit())
    }

    pub(crate) fn is_unsettled(&self, number: &WorkNumber) -> bool {
        self.unsettled.contains(number)
    }

    /// The works that are not settled, in the order of their numbers.
    pub(crate) fn unsettled(&self) -> impl Iterator<Item = &Held> + Clone {
        self.unsettled_numbered().map(|(_, held)| held)
    }

    /// [`Works::unsettled`], each with its number.
    pub(crate) fn unsettled_numbered(&self) -> impl Iterator<Item = (&WorkNumber, &Held)> + Clone {
        (self.unsettled.iter())
            .filter_map(|number| self.held.get_key_value(number))
            .inspect(|_| self.visit())
    }

    /// The works whose flow keeps a record of entries, settled ones included.
    pub(crate) fn receivers(&self) -> impl Iterator<Item = WorkNumber> + '_ {
        self.receivers.iter().copied()
    }

    /// The work of this number, to be changed, noted as changed.
    pub(crate) fn get_mut(&mut self, number: &WorkNumber) -> Option<ChangedWork<'_>> {
        self.note(*number);
        Some(ChangedWork {
            held: self.held.get_mut(number)?,
            unsettled: &mut self.unsettled,
            receivers: &mut self.receivers,
            items: &mut self.items,
            limits: &mut self.limits,
            waits: &mut self.waits,
            moments: &mut self.moments,
            growth: &mut self.growth,
            sums: &mut self.sums,
            answered: &self.answered,
        })
    }

    /// The work of this number, to be changed in what no reader reads of it: it is not noted as changed.
    pub(crate) fn get_mut_unread(&mut self, number: &WorkNumber) -> Option<&mut Held> {
        self.held.get_mut(number)
    }

    /// Notes the work as changed for what is read of it, though nothing of the work itself did.
    pub(crate) fn touch(&mut self, number: WorkNumber) {
        self.note(number);
    }

    fn note(&mut self, number: WorkNumber) {
        self.changed.get_mut().insert(number);
        self.changes.note(number);
    }

    /// How many readings of runs the works of the project hold.
    pub(crate) fn readings_of(&self, project: Option<&str>) -> usize {
        // default: a project no work of which was held has no reading.
        (self.sums.readings.get(&project.map(str::to_string)).copied()).unwrap_or_default()
    }

    /// How many readings of runs all the works hold.
    pub(crate) fn readings(&self) -> usize {
        self.sums.total
    }

    /// The works of the project that merged.
    pub(crate) fn merged_of(&self, project: Option<&str>) -> &BTreeSet<WorkNumber> {
        // default: a project no work of which merged has none that did.
        (self.sums.merged.get(&project.map(str::to_string))).unwrap_or(&self.sums.none)
    }

    /// The works changed after the place `after`, each once, and the place of the latest change.
    pub(crate) fn changed_since(&self, after: u64) -> (impl Iterator<Item = WorkNumber> + '_, u64) {
        (self.changes.since(after).inspect(|_| self.visit()), self.changes.place)
    }

    /// The place of the latest time something more happened to a work.
    pub(crate) fn growth(&self) -> u64 {
        self.growth.place
    }

    /// The works something more happened to after the place `after` of [`Works::growth`], in the order of their
    /// numbers.
    pub(crate) fn grown_since(&self, after: u64) -> BTreeSet<WorkNumber> {
        self.growth.since(after).inspect(|_| self.visit()).collect()
    }

    /// Holds the work under this number, in place of the one held under it, noted as changed.
    pub(crate) fn insert(&mut self, number: WorkNumber, mut held: Held) -> Option<Held> {
        self.note(number);
        if self.held.contains_key(&number) {
            self.limits.update(number, &mut held.rounds, &self.answered);
        } else {
            self.limits.replace(number, &mut held.rounds, &self.answered);
        }
        self.waits.update(number, &held.rounds);
        classify(&held, &mut self.unsettled, &mut self.receivers);
        index(&held, &mut self.items);
        grow(&held, &mut self.moments, &mut self.growth);
        self.sums.update(&held);
        self.held.insert(number, held)
    }

    /// The rounds of the works whose rounds a wait every work shares reads, beside when the latest came back
    /// ([`outage::Waits`]): those that may yet hold one or be under way, and those a round of which the service
    /// answered.
    pub(crate) fn waiting_rounds(&self) -> impl Iterator<Item = &outage::Rounds> + Clone {
        // In the order of the works' numbers, as the wait takes the first it finds.
        let numbers: BTreeSet<&WorkNumber> = (self.waits.may_stand().iter())
            .chain(self.answered.iter().map(|(number, ..)| number))
            .collect();
        numbers
            .into_iter()
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|number| self.held.get(number))
            .map(|held| &held.rounds)
            .inspect(|_| self.visit())
    }

    pub(crate) fn answer(&mut self, number: WorkNumber, run: decide::RunId, round: usize) {
        if self.answered.insert((number, run, round))
            && let Some(held) = self.held.get(&number)
        {
            self.limits.answered(number, run, round, &held.rounds, &self.answered);
        }
    }

    /// Holds no work under this number, noted as changed.
    #[cfg(test)]
    pub(crate) fn remove(&mut self, number: &WorkNumber) -> Option<Held> {
        self.note(*number);
        self.limits.remove(*number);
        self.waits.remove(*number);
        self.unsettled.remove(number);
        self.receivers.remove(number);
        self.sums.take(*number);
        let held = self.held.remove(number);
        if let Some(held) = &held {
            self.items.remove(held.item.number);
        }
        held
    }
}
