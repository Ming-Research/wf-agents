//! An item's record: its adding, each change made to it, and each thing a person did to its work (a pause, a letting
//! on, a cancel, an end outside the engine, a reopen, a text the owner wrote, a cell let go on past its limit), each
//! with when and by whom. What the engine or the outside did to the work is the work's history's, not its item's
//! record. The owner's page and `wf-agents show` read it a page at a time, the latest first, and look reads it whole:
//! the three read this one record.

use std::num::NonZeroUsize;

use driver::{Driver, Kept};
use serde::{Deserialize, Serialize};
use store::WorkNumber;

use crate::works::{self, Broken, FirstItem, ItemChange, ItemHistory, Step, Versions};

/// How many entries a page of the record holds where no other number is asked for: as many as the item's window shows
/// of a list at a time.
pub const PAGE: usize = 10;

/// The most entries a page of the record may be asked to hold.
pub const MOST: usize = 100;

/// A page of an item's record: the item as it was added; of the entries made before the time asked for, or of all, the
/// latest, as many as asked and every other entry made at the time of the oldest of them, so that no entry falls between
/// two pages; how many entries the record holds; and what comes before the page, where anything does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordPart {
    /// The item as it was added, which the page says whether or not it reaches its adding.
    pub first: FirstItem,
    /// When the item was added, where the page reaches its adding; none where entries come before the page.
    pub added: Option<u64>,
    /// The changes made to the item that the page holds, in the order they were made.
    pub changes: Vec<RecordChange>,
    /// The steps a person did to the item's work that the page holds, in the order of their places.
    pub steps: Vec<Step>,
    /// How many entries the record holds, those the page does not among them, its adding one of them.
    pub entries: u64,
    /// What comes before the page, where anything does.
    pub earlier: Option<RecordEarlier>,
}

/// A change made to an item, with its number among the item's changes, counted from one, by which it is told apart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordChange {
    pub number: u64,
    pub change: ItemChange,
}

/// What comes before a page of an item's record: the time the page before it is read below, that of the oldest entry
/// the page holds; and how many entries come before the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordEarlier {
    pub before: u64,
    pub entries: u64,
}

/// An entry of a page of the record, as it is given.
#[derive(Clone, Copy, Debug)]
pub enum Entry<'p> {
    /// The item's adding, at this time.
    Added(u64),
    Change(&'p RecordChange),
    Step(&'p Step),
}

impl RecordPart {
    /// Its entries in the order they were made: by their times, those made at one time its adding first, then the
    /// changes in the order they were made, then the steps in the order of their places.
    pub fn in_order(&self) -> Vec<Entry<'_>> {
        let mut entries: Vec<(u64, Of, Entry<'_>)> = self
            .added
            .map(|time| (time, Of::Added, Entry::Added(time)))
            .into_iter()
            .collect();
        entries.extend((self.changes.iter()).map(|change| {
            let at = Of::Change(change.number as usize);
            (change.change.time, at, Entry::Change(change))
        }));
        entries.extend((self.steps.iter()).map(|step| (step.time(), Of::Step(step.at(), 0), Entry::Step(step))));
        entries.sort_by_key(|(time, of, _)| (*time, *of));
        entries.into_iter().map(|(_, _, entry)| entry).collect()
    }
}

/// What an entry of the record is, which orders the entries made at one time: the adding first, then the changes by
/// their places among the item's, then the steps by their places, each with its place among the steps found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Of {
    Added,
    Change(usize),
    Step(u64, usize),
}

/// An item's record before its entries are worked out, each by its time and what it is, in the order they were made.
pub struct Record<'k> {
    kept: Kept<'k>,
    history: ItemHistory,
    steps: Vec<works::ByAPerson>,
    entries: Vec<(u64, Of)>,
}

impl<'k> Record<'k> {
    /// The record of the work kept, whose blocks have these versions.
    pub fn of(kept: Kept<'k>, blocks: &Versions) -> Result<Record<'k>, Broken> {
        let history = ItemHistory::of(kept.item, works::added_by(kept.work));
        let steps = works::by_a_person(kept, blocks)?;
        let mut entries = vec![(kept.item.added.0, Of::Added)];
        entries.extend((history.changes.iter().enumerate()).map(|(i, change)| (change.time, Of::Change(i))));
        for (i, step) in steps.iter().enumerate() {
            entries.push((step.time(kept.work)?, Of::Step(step.at.0, i)));
        }
        entries.sort_unstable();
        Ok(Record {
            kept,
            history,
            steps,
            entries,
        })
    }

    /// How many entries it holds, its adding one of them.
    pub fn count(&self) -> usize {
        self.entries.len()
    }

    /// The page of the entries made before this time, or of all: the latest `count` and every other entry made at the
    /// time of the oldest of them, the steps among them worked out.
    pub fn part(&self, blocks: &Versions, before: Option<u64>, count: NonZeroUsize) -> Result<RecordPart, Broken> {
        let below = match before {
            Some(before) => self.entries.partition_point(|(time, _)| *time < before),
            None => self.entries.len(),
        };
        let mut from = below.saturating_sub(count.get());
        if from < below {
            let oldest = self.entries[from].0;
            from = self.entries[..from].partition_point(|(time, _)| *time < oldest);
        }
        let mut part = RecordPart {
            first: self.history.first.clone(),
            added: None,
            changes: Vec::new(),
            steps: Vec::new(),
            entries: self.entries.len() as u64,
            earlier: (from > 0).then(|| RecordEarlier {
                before: self.entries[from].0,
                entries: from as u64,
            }),
        };
        for (time, of) in &self.entries[from..below] {
            match *of {
                Of::Added => part.added = Some(*time),
                Of::Change(i) => part.changes.push(RecordChange {
                    number: i as u64 + 1,
                    change: self.history.changes[i].clone(),
                }),
                Of::Step(_, i) => part.steps.push(self.steps[i].step(self.kept, blocks)?),
            }
        }
        part.changes.sort_by_key(|change| change.number);
        part.steps.sort_by_key(Step::at);
        Ok(part)
    }

    /// The whole record, as one page.
    pub fn whole(&self, blocks: &Versions) -> Result<RecordPart, Broken> {
        // default: a record holds its adding at least, and a page of every entry is one of as many as it holds.
        let all = NonZeroUsize::new(self.count()).unwrap_or(NonZeroUsize::MIN);
        self.part(blocks, None, all)
    }
}

impl RecordPart {
    /// The page of the record of the work of this number, as the driver holds it now: of the entries made before this
    /// time, or of all, the latest `count`; none where the driver has no such work.
    pub fn of(
        driver: &Driver,
        number: WorkNumber,
        before: Option<u64>,
        count: NonZeroUsize,
    ) -> Result<Option<RecordPart>, Broken> {
        let Some(kept) = driver.work(number) else {
            return Ok(None);
        };
        let blocks = (driver.versions_of(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no versions of it")))?;
        Record::of(kept, &blocks)?.part(&blocks, before, count).map(Some)
    }
}
