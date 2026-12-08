//! An item's record: its adding, each change made to it, and each thing a person did to its work (a pause, a letting
//! on, a cancel, an end outside the engine, a reopen, a text the owner wrote, a cell let go on past its limit), each
//! with when and by whom. What the engine or the outside did to the work is the work's history's, not its item's
//! record. The owner's page and `wf-agents show` read it a page at a time, the latest first, and look reads its latest
//! entries: the three read this one record. Its entries are kept as they come: the item's changes in the order of their
//! times in the store's item ([`store::Item::changes_by_time`]), and the entries its work holds in the driver's tally
//! ([`driver::history::Detail::record`]). A page finds where it begins in each by halving and walks back over both
//! together, so that it reads its own entries alone, whatever the length of the record.

use std::num::NonZeroUsize;

use decide::{BlockId, Seq};
use driver::history::{ByAPerson, Tally};
use driver::{Driver, Kept};
use serde::{Deserialize, Serialize};
use store::WorkNumber;

use crate::works::{self, Broken, FirstItem, ItemChange, Step, Versions};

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

#[cfg(test)]
thread_local! {
    /// How many entries of items' records were visited on this thread: each entry a walk over a record took, and each
    /// halving that found where a walk begins. What the tests of a read that must not pass over the whole record count.
    pub(crate) static RECORD_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts entries of a record visited ([`RECORD_READ`]).
#[cfg(test)]
fn count_read(entries: usize) {
    RECORD_READ.with(|read| read.set(read.get() + entries));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
fn count_read(_: usize) {}

/// An entry of an item's record, as a walk over the record finds it: its adding, a change by its position among the
/// item's changes, or an entry the item's work holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Added,
    Change(usize),
    Step(ByAPerson),
}

/// A walk back over an item's record from a time, the latest entry first, and of one time in the reverse of the
/// record's order: the entries the work holds by their places, then the changes by their positions, then the adding.
/// What is left of each list is a count from its start, so that how many entries come before where the walk stands is
/// known at every step.
pub struct Walk<'r> {
    item: &'r store::Item,
    steps: &'r [(u64, Seq, ByAPerson)],
    added: bool,
    changes: usize,
    left: usize,
}

impl<'r> Walk<'r> {
    /// The walk over the item's record, the entries its work holds being `steps`, from the entries made before this
    /// time, or from the latest: where it begins in each list is found by halving.
    pub(crate) fn new(item: &'r store::Item, steps: &'r [(u64, Seq, ByAPerson)], before: Option<u64>) -> Walk<'r> {
        let by_time = item.changes_by_time();
        let (added, changes, left) = match before {
            None => (true, by_time.len(), steps.len()),
            Some(before) => {
                count_read(2);
                (
                    item.added.0 < before,
                    by_time.partition_point(|&p| item.changes()[p].at.0 < before),
                    steps.partition_point(|(time, ..)| *time < before),
                )
            }
        };
        Walk {
            item,
            steps,
            added,
            changes,
            left,
        }
    }

    /// The time of the entry the walk takes next, and which list it is in: of one time, the entries the work holds
    /// (2) before the changes (1) before the adding (0).
    fn head(&self) -> Option<(u64, u8)> {
        let by_time = self.item.changes_by_time();
        let step = (self.left.checked_sub(1)).map(|i| (self.steps[i].0, 2));
        let change = (self.changes.checked_sub(1)).map(|i| (self.item.changes()[by_time[i]].at.0, 1));
        let added = self.added.then_some((self.item.added.0, 0));
        step.max(change).max(added)
    }

    /// The time of the entry the walk takes next; none where it has taken every entry.
    pub fn peek(&self) -> Option<u64> {
        self.head().map(|(time, _)| time)
    }

    /// How many entries come before where the walk stands.
    pub fn before(&self) -> usize {
        usize::from(self.added) + self.changes + self.left
    }
}

impl Iterator for Walk<'_> {
    type Item = (u64, Found);

    fn next(&mut self) -> Option<(u64, Found)> {
        let (time, list) = self.head()?;
        count_read(1);
        Some(match list {
            2 => {
                self.left -= 1;
                (time, Found::Step(self.steps[self.left].2))
            }
            1 => {
                self.changes -= 1;
                (time, Found::Change(self.item.changes_by_time()[self.changes]))
            }
            _ => {
                self.added = false;
                (time, Found::Added)
            }
        })
    }
}

/// Of a walk back over a record, the latest `count` entries and every other entry made at the time of the oldest of
/// them, so that no entry falls between two pages, the latest first; with what comes before them, where anything does.
fn page(mut back: Walk<'_>, count: usize) -> (Vec<(u64, Found)>, Option<RecordEarlier>) {
    let mut found: Vec<(u64, Found)> = back.by_ref().take(count).collect();
    if let Some(&(oldest, _)) = found.last() {
        while back.peek() == Some(oldest) {
            found.extend(back.next());
        }
    }
    let earlier = match (found.last(), back.before()) {
        (Some(&(oldest, _)), before) if before > 0 => Some(RecordEarlier {
            before: oldest,
            entries: before as u64,
        }),
        _ => None,
    };
    (found, earlier)
}

/// An item's record as it is kept: the item, its changes in the order of their times, and the entries its work holds,
/// in the order of their times and places, as the driver's tally keeps them.
pub struct Record<'k> {
    kept: Kept<'k>,
    steps: &'k [(u64, Seq, ByAPerson)],
}

impl<'k> Record<'k> {
    /// The record of the work kept, whose tally keeps the entries the work holds; refused where an entry of it has no
    /// time, as the page's reading of the runs refuses one.
    pub fn of(kept: Kept<'k>, tally: &'k Tally) -> Result<Record<'k>, Broken> {
        let detail = tally.detail();
        if let Some(at) = detail.record_fault {
            return Err(Broken(format!("the entry at {} has no time", at.0)));
        }
        Ok(Record {
            kept,
            steps: &detail.record,
        })
    }

    /// How many entries it holds, its adding one of them.
    pub fn count(&self) -> usize {
        1 + self.kept.item.changes().len() + self.steps.len()
    }

    /// A walk back over its entries made before this time, or over all, the latest first.
    pub fn back(&self, before: Option<u64>) -> Walk<'k> {
        Walk::new(self.kept.item, self.steps, before)
    }

    /// The page of the entries made before this time, or of all: the latest `count` and every other entry made at the
    /// time of the oldest of them, worked out.
    pub fn part(&self, driver: &Driver, before: Option<u64>, count: NonZeroUsize) -> Result<RecordPart, Broken> {
        let (found, earlier) = page(self.back(before), count.get());
        self.worked_out(driver, &found, earlier)
    }

    /// These entries of the record, found by a walk over it, worked out as a page that holds them, with what comes
    /// before them: the steps each worked out alone, its write's version read of the blocks these entries write alone.
    pub fn worked_out(
        &self,
        driver: &Driver,
        found: &[(u64, Found)],
        earlier: Option<RecordEarlier>,
    ) -> Result<RecordPart, Broken> {
        let (kept, item) = (self.kept, self.kept.item);
        let records = &kept.work.records;
        let mut blocks: Vec<BlockId> = (found.iter())
            .filter_map(|(_, found)| match found {
                Found::Step(ByAPerson::Wrote(i)) => Some(records.written[*i].block.clone()),
                _ => None,
            })
            .collect();
        blocks.sort();
        blocks.dedup();
        let number = kept.head.number;
        let versions = match blocks.is_empty() {
            true => Versions::new(),
            false => (driver.versions_of_blocks(number, &blocks))
                .ok_or_else(|| Broken(format!("the driver shows {number} and has no versions of it")))?,
        };
        let mut part = RecordPart {
            first: FirstItem::of(item, works::added_by(kept.work)),
            added: None,
            changes: Vec::new(),
            steps: Vec::new(),
            entries: self.count() as u64,
            earlier,
        };
        // In the order they were made, the earliest first.
        for &(time, found) in found.iter().rev() {
            match found {
                Found::Added => part.added = Some(time),
                Found::Change(position) => part.changes.push(RecordChange {
                    number: position as u64 + 1,
                    change: ItemChange::of(&item.changes()[position]),
                }),
                Found::Step(by) => part.steps.push(works::step_by_a_person(kept, &versions, by)?),
            }
        }
        part.changes.sort_by_key(|change| change.number);
        part.steps.sort_by_key(Step::at);
        Ok(part)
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
        let tally = (driver.tally(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no tally of it")))?;
        Record::of(kept, tally)?.part(driver, before, count).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use store::{Change, First, ItemNumber};
    use work::Time;

    use super::*;

    /// An item added at time 0, with these changes made in turn: each a title, at the time given.
    fn item_with(changes: &[u64]) -> store::Item {
        let first = First {
            title: "first".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let changes = (changes.iter().enumerate())
            .map(|(i, at)| Change {
                at: Time(*at),
                what: store::ItemChange::Title(format!("title {i}")),
                why: None,
                by: None,
            })
            .collect();
        store::Item::new(ItemNumber(1), Time(0), first, changes)
    }

    /// The record whole, sorted as the record orders its entries, each by its time and what it is, a step by its place.
    fn whole(item: &store::Item, steps: &[(u64, Seq, ByAPerson)]) -> Vec<(u64, Of)> {
        let mut entries = vec![(item.added.0, Of::Added)];
        entries.extend((item.changes().iter().enumerate()).map(|(i, change)| (change.at.0, Of::Change(i))));
        entries.extend((steps.iter().enumerate()).map(|(k, (time, at, _))| (*time, Of::Step(at.0, k))));
        entries.sort_unstable();
        entries
    }

    /// The page cut from the whole record sorted, as a page was cut before its entries were kept: of the entries made
    /// before `before`, or of all, the latest `count` and every other made at the time of the oldest of them; with what
    /// comes before them.
    fn cut(entries: &[(u64, Of)], before: Option<u64>, count: usize) -> (Vec<(u64, Of)>, Option<RecordEarlier>) {
        // default: with no time asked for, the page is of every entry.
        let below = before.map_or(entries.len(), |before| {
            entries.partition_point(|(time, _)| *time < before)
        });
        let mut from = below.saturating_sub(count);
        if from < below {
            let oldest = entries[from].0;
            from = entries[..from].partition_point(|(time, _)| *time < oldest);
        }
        let earlier = (from > 0).then(|| RecordEarlier {
            before: entries[from].0,
            entries: from as u64,
        });
        (entries[from..below].to_vec(), earlier)
    }

    /// The entries a walk found, the earliest first, each as the whole record names it: a step by its place and its
    /// position among the steps, as `steps` gives them by what each is.
    fn named(found: &[(u64, Found)], steps: &BTreeMap<ByAPerson, (u64, usize)>) -> Vec<(u64, Of)> {
        (found.iter().rev())
            .map(|&(time, found)| {
                let of = match found {
                    Found::Added => Of::Added,
                    Found::Change(i) => Of::Change(i),
                    Found::Step(by) => {
                        let (at, k) = steps[&by];
                        Of::Step(at, k)
                    }
                };
                (time, of)
            })
            .collect()
    }

    // Every page of a record of 5,000 entries, changes and the entries its work holds, many made at one time with
    // pages' edges among them, and changes made at times out of their order, is the page cut from the whole record
    // sorted: the same entries and the same count of those before it. Each page visits its own entries, those of the
    // time of its oldest, and the two halvings that find where it begins, however long the record; and the count is the
    // whole record's. Fails where a page reads the record whole, leaves out or repeats an entry at a page's edge, or
    // orders the changes as they were made.
    #[test]
    fn every_page_of_a_long_record_is_the_page_cut_from_the_whole_and_reads_its_own_entries_alone() {
        // Three entries to a time, and every seventh change set a minute back.
        let times: Vec<u64> = (0..2_500u64)
            .map(|n| match n % 7 {
                6 => (n / 3 * 1_000).saturating_sub(60_000),
                _ => n / 3 * 1_000 + 1,
            })
            .collect();
        let item = item_with(&times);
        let steps: Vec<(u64, Seq, ByAPerson)> = (0..2_499u64)
            .map(|n| (n / 3 * 1_000 + 1, Seq(n + 1), ByAPerson::Wrote(n as usize)))
            .collect();
        let entries = whole(&item, &steps);
        assert_eq!(entries.len(), 5_000);
        let named_steps: BTreeMap<ByAPerson, (u64, usize)> = (steps.iter().enumerate())
            .map(|(k, (_, at, by))| (*by, (at.0, k)))
            .collect();
        let mut before = None;
        let mut pages = 0;
        loop {
            let read = RECORD_READ.with(std::cell::Cell::get);
            let (found, earlier) = page(Walk::new(&item, &steps, before), PAGE);
            let visited = RECORD_READ.with(std::cell::Cell::get) - read;
            let (want, want_earlier) = cut(&entries, before, PAGE);
            assert_eq!(named(&found, &named_steps), want, "the page before {before:?}");
            assert_eq!(earlier, want_earlier, "what comes before the page before {before:?}");
            let halvings = if before.is_some() { 2 } else { 0 };
            assert_eq!(
                visited,
                found.len() + halvings,
                "the page before {before:?} visits its own entries alone"
            );
            pages += 1;
            match earlier {
                Some(earlier) => before = Some(earlier.before),
                None => break,
            }
        }
        assert!(pages > 300, "{pages} pages");
    }
}
