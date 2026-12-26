//! The works the driver holds, and which of them are settled.
//!
//! A work is settled where it has ended, nothing of it is under way, and its time is kept: nothing more happens to it
//! but what someone else does to it. Every step and every read of the engine goes over the works that are not settled
//! ([`Works::unsettled`]); going over every work ([`Works::every`]) is said by name, and there is no iteration that
//! does not say which of the two it means, so that the loop's time does not grow with the works that have ended by
//! accident.
//!
//! A work that is not settled is held whole. Of a settled one its [`Brief`] and what is left of its records
//! ([`crate::left::Left`]) are held, and its records only while they are read or for a while after: what goes over
//! every work is given the brief, which holds no records, so that nothing of a pass can come to read them all. Whoever
//! names one work asks the driver for it whole ([`crate::Driver::whole`], [`crate::Driver::make_whole`]).

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use store::WorkNumber;

use crate::left::{Gone, Left};
use crate::{Brief, End, Held, Standing, judged, outage};

/// How many runs the settled works held whole may have in all, the one read last apart, which is held whatever its
/// size: about two of the largest works, so that reading one again and again reads the store once.
pub(crate) const WHOLE_RUNS: usize = 2_000;

/// A work as it is held under its number.
enum Slot {
    /// Whole: it is not settled, or changed since what is left of it was last worked out.
    Whole(Box<Held>),
    /// Settled, and taken in by all that keeps something of the works: its brief, what is left of its records, and the
    /// whole while it is read.
    Settled(Box<Settled>),
}

struct Settled {
    brief: Brief,
    left: Left,
    whole: OnceCell<Box<Held>>,
    /// When the whole was last read, by the count of such reads ([`Works::reads`]).
    read: Cell<u64>,
}

impl Slot {
    fn brief(&self) -> &Brief {
        match self {
            Slot::Whole(held) => &held.brief,
            Slot::Settled(settled) => &settled.brief,
        }
    }

    fn whole(&self) -> Option<&Held> {
        match self {
            Slot::Whole(held) => Some(held),
            Slot::Settled(settled) => settled.whole.get().map(|held| &**held),
        }
    }

    fn rounds(&self) -> Option<&outage::Rounds> {
        match self {
            Slot::Whole(held) => Some(&held.rounds),
            Slot::Settled(settled) => settled.left.rounds.as_ref(),
        }
    }
}

/// A work as a pass over every work reads it: its brief, with what is left of its records where they were let go, or
/// the whole where it is held so.
#[derive(Clone, Copy)]
pub(crate) enum Seen<'a> {
    Whole(&'a Held),
    Left(&'a Brief, &'a Left),
}

impl<'a> Seen<'a> {
    pub(crate) fn brief(self) -> &'a Brief {
        match self {
            Seen::Whole(held) => &held.brief,
            Seen::Left(brief, _) => brief,
        }
    }

    /// How far the work has gone, as changes of its item are judged.
    pub(crate) fn gone(self) -> Gone {
        match self {
            Seen::Whole(held) => Gone::of(held),
            Seen::Left(_, left) => left.gone,
        }
    }

    /// What the work adds to the judgments of its flow.
    pub(crate) fn part(self, model_of: crate::prices::ModelOf<'_>) -> &'a judged::Part {
        match self {
            Seen::Whole(held) => held.part(model_of),
            Seen::Left(_, left) => &left.part,
        }
    }
}

/// The works the driver holds, by their numbers: a work is changed only through [`Works::get_mut`] and
/// [`Works::insert`], which note it and keep which works are settled.
#[derive(Default)]
pub(crate) struct Works {
    held: BTreeMap<WorkNumber, Slot>,
    /// The settled works held as [`Slot::Whole`]: they changed, and what is left of them is to be worked out.
    unreduced: BTreeSet<WorkNumber>,
    /// The settled works whose whole is held.
    whole: RefCell<BTreeSet<WorkNumber>>,
    /// How many times a settled work was read whole.
    reads: Cell<u64>,
    /// How many times a work was loaded from the store, for the tests of what a read costs.
    loaded: Cell<u64>,
    /// The most settled works held whole at once, as their records were last loaded or let go, for the tests of what is
    /// held.
    most_whole: Cell<usize>,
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
    /// The projects a work of which landed on main since these were last taken.
    pub(crate) landed: BTreeSet<String>,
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
    unreduced: &'a mut BTreeSet<WorkNumber>,
    receivers: &'a mut BTreeSet<WorkNumber>,
    items: &'a mut store::standing::Index,
    limits: &'a mut outage::Limits,
    waits: &'a mut outage::Waits,
    moments: &'a mut BTreeMap<WorkNumber, usize>,
    growth: &'a mut Log,
    sums: &'a mut Sums,
    answered: &'a BTreeSet<(WorkNumber, decide::RunId, usize)>,
    /// Whether it had landed as it was taken out to be changed.
    had_landed: bool,
    landed: &'a mut BTreeSet<String>,
}

impl Drop for ChangedWork<'_> {
    fn drop(&mut self) {
        let number = self.held.head.number;
        self.limits.update(number, &mut self.held.rounds, self.answered);
        self.waits.update(number, &self.held.rounds);
        classify(self.held, (self.unsettled, self.unreduced), self.receivers);
        index(self.held, self.items);
        grow(self.held, self.moments, self.growth);
        self.sums.update(self.held);
        if !self.had_landed
            && self.held.standing == Standing::Ended(End::Merged)
            && let Some(project) = &self.held.item.project
        {
            self.landed.insert(project.clone());
        }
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

fn classify(
    held: &Held,
    (unsettled, unreduced): (&mut BTreeSet<WorkNumber>, &mut BTreeSet<WorkNumber>),
    receivers: &mut BTreeSet<WorkNumber>,
) {
    let number = held.head.number;
    let (to, from) = match settled(held) {
        true => (unreduced, unsettled),
        false => (unsettled, unreduced),
    };
    to.insert(number);
    from.remove(&number);
    match held.records_entries() {
        true => receivers.insert(number),
        false => receivers.remove(&number),
    };
}

/// The work of this number, held whole: of a settled one, only where it was asked for whole before
/// ([`crate::Driver::make_whole`]).
impl std::ops::Index<&WorkNumber> for Works {
    type Output = Held;

    fn index(&self, number: &WorkNumber) -> &Held {
        self.whole(number).expect("the work is held whole")
    }
}

impl Works {
    /// The brief of the work of this number.
    pub(crate) fn get(&self, number: &WorkNumber) -> Option<&Brief> {
        self.held.get(number).map(Slot::brief)
    }

    /// The work of this number where it is held whole now: none of a settled one whose records are let go, which
    /// whoever kept something of it has taken in as it is ([`crate::Driver::reduce`]). Whoever needs the work itself
    /// asks [`crate::Driver::whole`].
    pub(crate) fn whole(&self, number: &WorkNumber) -> Option<&Held> {
        let slot = self.held.get(number)?;
        if let Slot::Settled(settled) = slot {
            self.reads.set(self.reads.get() + 1);
            settled.read.set(self.reads.get());
        }
        slot.whole()
    }

    /// Holds the work, just loaded from the store, whole beside its brief, and gives it.
    pub(crate) fn hold_loaded(&self, number: WorkNumber, held: Held) -> Option<&Held> {
        if let Slot::Settled(settled) = self.held.get(&number)? {
            settled.whole.get_or_init(|| Box::new(held));
            self.whole.borrow_mut().insert(number);
            self.note_most_whole();
        }
        self.whole(&number)
    }

    /// Notes a work as loaded from the store.
    pub(crate) fn note_loaded(&self) {
        self.loaded.set(self.loaded.get() + 1);
    }

    /// How many times a work was loaded from the store.
    pub(crate) fn loaded(&self) -> u64 {
        self.loaded.get()
    }

    /// How many settled works are held whole.
    pub(crate) fn settled_whole(&self) -> usize {
        self.whole.borrow().len() + self.unreduced.len()
    }

    fn note_most_whole(&self) {
        self.most_whole.set(self.most_settled_whole());
    }

    /// The most settled works that were held whole at once.
    pub(crate) fn most_settled_whole(&self) -> usize {
        self.most_whole.get().max(self.settled_whole())
    }

    /// How many runs the settled works held whole have in all.
    pub(crate) fn settled_runs(&self) -> usize {
        (self.whole.borrow().iter().chain(&self.unreduced))
            .filter_map(|number| Some(self.held.get(number)?.whole()?.work.records.started.len()))
            .sum()
    }

    /// What is left of the settled work of this number, whose records were taken in.
    pub(crate) fn left(&self, number: &WorkNumber) -> Option<(&Brief, &Left)> {
        match self.held.get(number)? {
            Slot::Whole(_) => None,
            Slot::Settled(settled) => Some((&settled.brief, &settled.left)),
        }
    }

    /// The settled works that changed since what is left of them was worked out.
    pub(crate) fn unreduced(&self) -> Vec<WorkNumber> {
        self.unreduced.iter().copied().collect()
    }

    /// Keeps of the settled work what is left of it, the whole beside it until it is let go ([`Works::let_go`]).
    pub(crate) fn reduce(&mut self, number: WorkNumber, left: Left) {
        let Some(slot) = self.held.remove(&number) else {
            return;
        };
        let slot = match slot {
            Slot::Whole(held) => {
                let brief = held.brief.clone();
                self.reads.set(self.reads.get() + 1);
                self.whole.get_mut().insert(number);
                Slot::Settled(Box::new(Settled {
                    brief,
                    left,
                    whole: OnceCell::from(held),
                    read: Cell::new(self.reads.get()),
                }))
            }
            settled => settled,
        };
        self.unreduced.remove(&number);
        self.held.insert(number, slot);
    }

    /// Lets go of the records of the settled works read longest ago, until those held have at most `runs` runs in all;
    /// the one read last is held whatever its size, but where `runs` is 0.
    pub(crate) fn let_go(&mut self, runs: usize) {
        // They only become more until they are let go here.
        self.note_most_whole();
        if self.whole.get_mut().is_empty() {
            return;
        }
        let mut held: Vec<(u64, WorkNumber, usize)> = (self.whole.get_mut().iter())
            .filter_map(|number| match self.held.get(number)? {
                Slot::Settled(settled) => {
                    let whole = settled.whole.get()?;
                    Some((settled.read.get(), *number, whole.work.records.started.len()))
                }
                Slot::Whole(_) => None,
            })
            .collect();
        held.sort_unstable_by_key(|(read, ..)| std::cmp::Reverse(*read));
        let mut sum = 0;
        for (at, (_, number, size)) in held.into_iter().enumerate() {
            sum += size;
            if (at == 0 && runs > 0) || sum <= runs {
                continue;
            }
            self.whole.get_mut().remove(&number);
            if let Some(Slot::Settled(settled)) = self.held.get_mut(&number) {
                settled.whole.take();
            }
        }
    }

    pub(crate) fn contains_key(&self, number: &WorkNumber) -> bool {
        self.held.contains_key(number)
    }

    /// The highest number of a work held.
    pub(crate) fn last_number(&self) -> Option<WorkNumber> {
        self.held.keys().next_back().copied()
    }

    /// The brief of the work of this number, counted as one gone over, for the reads that must go over no settled work.
    pub(crate) fn read(&self, number: WorkNumber) -> Option<&Brief> {
        self.visit();
        self.get(&number)
    }

    /// The work of this number where it is not settled, whole, counted as one gone over.
    pub(crate) fn read_going(&self, number: WorkNumber) -> Option<&Held> {
        self.visit();
        self.going(&number)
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
    pub(crate) fn every(&self) -> impl Iterator<Item = &Brief> + Clone {
        self.held.values().map(Slot::brief).inspect(|_| self.visit())
    }

    /// [`Works::every`], each with its number.
    pub(crate) fn every_numbered(&self) -> impl Iterator<Item = (&WorkNumber, &Brief)> + Clone {
        (self.held.iter())
            .map(|(number, slot)| (number, slot.brief()))
            .inspect(|_| self.visit())
    }

    /// [`Works::every`], each with what is left of its records, or whole where it is held so.
    pub(crate) fn every_seen(&self) -> impl Iterator<Item = Seen<'_>> + Clone {
        (self.held.values()).inspect(|_| self.visit()).map(|slot| match slot {
            Slot::Whole(held) => Seen::Whole(held),
            Slot::Settled(settled) => Seen::Left(&settled.brief, &settled.left),
        })
    }

    /// The work of this number as [`Works::every_seen`] gives it.
    pub(crate) fn seen(&self, number: &WorkNumber) -> Option<Seen<'_>> {
        Some(match self.held.get(number)? {
            Slot::Whole(held) => Seen::Whole(held),
            Slot::Settled(settled) => Seen::Left(&settled.brief, &settled.left),
        })
    }

    /// The work of this number where it is not settled: one that is settled has nothing under way and is owed nothing.
    pub(crate) fn going(&self, number: &WorkNumber) -> Option<&Held> {
        self.unsettled
            .get(number)
            .and_then(|number| self.held.get(number)?.whole())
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
            .filter_map(|number| Some((number, self.held.get(number)?.whole()?)))
            .inspect(|_| self.visit())
    }

    /// The works whose flow keeps a record of entries, settled ones included.
    pub(crate) fn receivers(&self) -> impl Iterator<Item = WorkNumber> + '_ {
        self.receivers.iter().copied()
    }

    /// The work held whole, to be changed: a settled one is whole by right from here, until what is left of it is
    /// worked out again. None of one whose records are let go, which is loaded before it is changed
    /// ([`crate::Driver::make_whole`]).
    fn whole_mut<'a>(
        held: &'a mut BTreeMap<WorkNumber, Slot>,
        whole: &mut RefCell<BTreeSet<WorkNumber>>,
        number: &WorkNumber,
    ) -> Option<&'a mut Held> {
        if let Some(Slot::Settled(settled)) = held.get_mut(number) {
            let Some(loaded) = settled.whole.take() else {
                debug_assert!(false, "{number} is loaded before it is changed");
                return None;
            };
            whole.get_mut().remove(number);
            held.insert(*number, Slot::Whole(loaded));
        }
        match held.get_mut(number)? {
            Slot::Whole(held) => Some(held),
            Slot::Settled(_) => None,
        }
    }

    /// The work of this number, to be changed, noted as changed.
    pub(crate) fn get_mut(&mut self, number: &WorkNumber) -> Option<ChangedWork<'_>> {
        self.note(*number);
        let held = Works::whole_mut(&mut self.held, &mut self.whole, number)?;
        Some(ChangedWork {
            had_landed: held.standing == Standing::Ended(End::Merged),
            held,
            landed: &mut self.landed,
            unsettled: &mut self.unsettled,
            unreduced: &mut self.unreduced,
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
        match self.held.get_mut(number)? {
            Slot::Whole(held) => Some(held),
            // A settled work is brought into it as it is loaded.
            Slot::Settled(_) => None,
        }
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

    /// The projects of the works held.
    pub(crate) fn projects(&self) -> BTreeSet<Option<String>> {
        self.sums.readings.keys().cloned().collect()
    }

    /// The projects a work of which merged.
    pub(crate) fn projects_merged(&self) -> BTreeSet<Option<String>> {
        (self.sums.merged.iter())
            .filter(|(_, works)| !works.is_empty())
            .map(|(project, _)| project.clone())
            .collect()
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
    pub(crate) fn insert(&mut self, number: WorkNumber, mut held: Held) {
        self.note(number);
        if self.held.contains_key(&number) {
            self.limits.update(number, &mut held.rounds, &self.answered);
        } else {
            self.limits.replace(number, &mut held.rounds, &self.answered);
        }
        self.waits.update(number, &held.rounds);
        classify(&held, (&mut self.unsettled, &mut self.unreduced), &mut self.receivers);
        index(&held, &mut self.items);
        grow(&held, &mut self.moments, &mut self.growth);
        self.sums.update(&held);
        self.whole.get_mut().remove(&number);
        self.held.insert(number, Slot::Whole(Box::new(held)));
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
            .filter_map(|number| self.held.get(number)?.rounds())
            .inspect(|_| self.visit())
    }

    /// Whether a wait every work shares may stand by the rounds of the work ([`Works::waiting_rounds`]).
    pub(crate) fn waits_on(&self, number: WorkNumber) -> bool {
        self.waits.may_stand().contains(&number) || self.answered.iter().any(|(answered, ..)| *answered == number)
    }

    pub(crate) fn answer(&mut self, number: WorkNumber, run: decide::RunId, round: usize) {
        if self.answered.insert((number, run, round))
            && let Some(rounds) = self.held.get(&number).and_then(Slot::rounds)
        {
            self.limits.answered(number, run, round, rounds, &self.answered);
        }
    }

    /// Holds no work under this number, noted as changed.
    #[cfg(test)]
    pub(crate) fn remove(&mut self, number: &WorkNumber) -> Option<Box<Held>> {
        self.note(*number);
        self.limits.remove(*number);
        self.waits.remove(*number);
        self.unsettled.remove(number);
        self.unreduced.remove(number);
        self.whole.get_mut().remove(number);
        self.receivers.remove(number);
        self.sums.take(*number);
        let slot = self.held.remove(number)?;
        self.items.remove(slot.brief().item.number);
        match slot {
            Slot::Whole(held) => Some(held),
            Slot::Settled(mut settled) => settled.whole.take(),
        }
    }
}
