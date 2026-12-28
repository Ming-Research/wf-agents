//! The index of a work's records kept with them between readings ([`KeptIndex`]): each reading brings it up to the
//! records with the entries added since it was last read, and checks those entries alone, so that what a reading of a
//! work whose records keep growing reads grows with what was added, not with the work's history.
//!
//! The index brought up so is the index built anew from the whole records ([`Index::of`]), and what its check finds is
//! what the whole check finds ([`check`]): where the new entries are not those of a work that went on in order, it is
//! built anew instead. The check is worked out only for a reading that asks for it ([`Checked`]), and then kept, so
//! that a reading of the runs alone pays for no check. Built with debug assertions, as the tests are, an index caught up
//! by the entries added is held to the one built anew, and its check, where it has one, to the whole check, at the
//! first catch-up after the index was built anew and at every third after it ([`CHECKED_ONE_IN`]). An index read again
//! with nothing added needs no such check: the records' lists are only added to, and the one way to change an
//! entry in place empties the index kept ([`Records::change_in_place`]). So a reading whose lists have the lengths the
//! index read them at takes it as it is, with nothing else worked out. An index built anew in the reading is that index
//! already, and is not built again to be held to itself.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use super::{
    BlockAt, Copies, FinishAt, Index, Placed, RunAt, RunDid, VersionAt, WriteAt, check, named, put_in_fault, told_of,
};
use crate::flow::{BlockId, CellId};
use crate::list::List;
use crate::questions::{Entries, Standing};
use crate::records::{
    Bearing, Finished, HaltId, Halted, Heard, Held, Outsider, PutIn, Questioned, Reach, RecordFault, Records, Returned,
    RunId, Seq, Started, Write, Written,
};
use crate::shared::Part;

/// How many lists of entries the records hold: those `Records::entry_places` reads, in its order.
const LISTS: usize = 30;
const EXCHANGE_RELEASES: usize = 28;

/// Of how many catch-ups of an index one is held to the index built anew, built with debug assertions: the first after
/// the index was built anew, and every third after it ([`Kept::catch_ups`]). Holding every catch-up cost 9.27 s of a
/// full run's tests, against 10 s for every debug check together (`research/debug-checks-bound-measured.md`). A wrong
/// index is found at the next catch-up held, later than the one that made it, and the readings between read it; a fault
/// a later catch-up mends before the next one held is not found. Which catch-ups are held is fixed for records whose
/// readings and entries come in the same order every run; a test that reads from several threads may hold others from
/// run to run.
#[cfg(debug_assertions)]
const CHECKED_ONE_IN: u32 = 3;

// The position of each list the index reads among them.
const STARTED: usize = 0;
const ROUNDS: usize = 1;
const RETURNED: usize = 2;
const HALTED: usize = 3;
const DONE: usize = 4;
const HELD: usize = 5;
const FINISHED: usize = 6;
const ABANDONED: usize = 7;
const PUT_IN: usize = 8;
const HURRIED: usize = 9;
const WRITTEN: usize = 10;
const QUESTIONS: usize = 11;
const ANSWERS: usize = 12;
const LET_GO: usize = 13;
const PAUSES: usize = 14;
const CLEARS: usize = 16;
const READ_MARKS: usize = 17;
const MERGE_SETTLED: usize = 19;
const REOPENS: usize = 21;
const GATHERED: usize = 24;
const CALL_PROGRESS: usize = 25;

/// The index of a work's records kept with them between readings, in [`Records`]: no record of the work. Records
/// compare, print and serialize as though it were not there, and a copy of the records shares it until either is read
/// with entries the other lacks.
#[derive(Default)]
pub struct KeptIndex(Mutex<Option<Arc<Kept>>>);

impl KeptIndex {
    /// Where the index is kept, whatever a reading that panicked while it held it left there: the lock is held only to
    /// take the index out or to put it back, so it holds an index as a reading left it whole, or none.
    fn slot(&self) -> MutexGuard<'_, Option<Arc<Kept>>> {
        match self.0.lock() {
            Ok(slot) => slot,
            // default: the slot holds a whole index or none, whatever panicked, and a reading builds one anew where
            // it finds none.
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl Clone for KeptIndex {
    fn clone(&self) -> Self {
        KeptIndex(Mutex::new(self.slot().clone()))
    }
}

/// The kept index is no record: two records compare as their entries do.
impl PartialEq for KeptIndex {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for KeptIndex {}

impl fmt::Debug for KeptIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KeptIndex")
    }
}

/// An index of records, with what bringing it up to them as they grow needs beside it.
struct Kept {
    index: Index,
    /// How far each list of the records was read, in the order `Records::entry_places` reads them.
    lists: [ListRead; LISTS],
    /// What checking the records read found ([`check`]), once a reading asked for it: kept as the index is brought up,
    /// the new entries being checked alone, and worked out anew only where it was not.
    checked: OnceLock<Result<(), RecordFault>>,
    /// The cell each question that holds the work holds it at, by the question's name.
    holding: BTreeMap<String, CellId>,
    /// The records as they stood before each place the debug check of what a run was told asked for, a run's start,
    /// each with its index built anew ([`Checked::copy_before`]): made once while this index lives, as entries added in
    /// order come after its latest place, so that the entries before a place it holds do not change, and an entry added
    /// out of order or a change in place builds or empties the index and drops them with it. Each is behind an `Arc`,
    /// so that a copy of this index, made as a copy of the records catches up, shares them. Built with debug assertions
    /// only.
    #[cfg(debug_assertions)]
    befores: Befores,
    /// How many catch-ups the index has had since it was built anew, which say the ones held to the index built anew
    /// ([`CHECKED_ONE_IN`]). A copy of the index, made as a copy of the records catches up with entries the other
    /// lacks, carries the count on, so that each copy counts its own catch-ups from where the index they shared stood:
    /// none skips a turn another took, and none takes one twice. Built with debug assertions only.
    #[cfg(debug_assertions)]
    catch_ups: u32,
}

/// The records as they stood before each of some places, each with its index built anew, by the place.
#[cfg(debug_assertions)]
type Befores = Mutex<BTreeMap<Seq, Arc<(Records, Index)>>>;

/// The copies before places kept with an index ([`Kept::befores`]), whatever a check that panicked while it held them
/// left there: each copy is put in whole or not at all.
#[cfg(debug_assertions)]
fn befores(kept: &Befores) -> MutexGuard<'_, BTreeMap<Seq, Arc<(Records, Index)>>> {
    match kept.lock() {
        Ok(befores) => befores,
        // default: the map holds whole copies, whatever panicked, and a copy not there is made again.
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// A copy of the kept index, made where a copy of the records shares it and the records are read with entries it lacks
/// (`Arc::make_mut` in [`brought_up`]): its shared parts are shared, and every entry of its plain parts is copied, and
/// counted so ([`Copies`]), as the shared structures count what they copy.
impl Clone for Kept {
    fn clone(&self) -> Self {
        let Kept {
            index,
            lists,
            checked,
            holding,
            #[cfg(debug_assertions)]
                befores: kept_befores,
            #[cfg(debug_assertions)]
            catch_ups,
        } = self;
        crate::shared::count_copied(index.copies() + holding.len());
        Kept {
            index: index.clone(),
            lists: *lists,
            checked: checked.clone(),
            holding: holding.clone(),
            #[cfg(debug_assertions)]
            befores: Mutex::new(befores(kept_befores).clone()),
            #[cfg(debug_assertions)]
            catch_ups: *catch_ups,
        }
    }
}

/// How far a list was read: how many of its entries, and the place of the last of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ListRead {
    len: usize,
    last: Option<Seq>,
}

/// A list as it stands against where it was read: how many entries it has, the place of its entry at the last position
/// read, and the places of the entries after it.
struct Tail {
    len: usize,
    before: Option<Seq>,
    places: Vec<Seq>,
}

/// The list as it stands against `from` entries read of it, each entry's place as `at` gives it, read without counting:
/// of a list that holds its entries from a position on, the entry before `from` is read where the list holds it.
fn tail<T>(list: &List<T>, from: usize, at: impl Fn(&T) -> Seq) -> Tail {
    let before = (from.checked_sub(1))
        .filter(|&i| i >= list.held_from() && i < list.len())
        .map(|i| at(list.at(i)));
    let places = list.tail_from(from).iter().map(&at).collect();
    Tail {
        len: list.len(),
        before,
        places,
    }
}

/// The entries of the list after the first `from`, each with its position in the list, read without counting.
fn positioned<T>(list: &List<T>, from: usize) -> impl Iterator<Item = (usize, &T)> {
    (list.tail_from(from).iter().enumerate()).map(move |(k, entry)| (from + k, entry))
}

/// Each list of the records with its position among them and how an entry's place is read, in the order
/// `Records::entry_places` reads them: `$each!(list, position, place)` for each, so that every reading of the lists in
/// that order is written from this one list.
macro_rules! each_list {
    ($r:expr, $each:ident) => {
        [
            $each!(&$r.started, STARTED, |e| e.at),
            $each!(&$r.rounds, ROUNDS, |e| e.at),
            $each!(&$r.returned, RETURNED, |e| e.at),
            $each!(&$r.halted, HALTED, |e| e.at),
            $each!(&$r.done, DONE, |e| e.at),
            $each!(&$r.held, HELD, |e| e.at),
            $each!(&$r.finished, FINISHED, |e| e.at),
            $each!(&$r.abandoned, ABANDONED, |e| e.at),
            $each!(&$r.put_in, PUT_IN, |e| e.at),
            $each!(&$r.hurried, HURRIED, |e| e.at),
            $each!(&$r.written, WRITTEN, |e| e.at),
            $each!(&$r.questions, QUESTIONS, |e| e.at),
            $each!(&$r.answers, ANSWERS, |e| e.at),
            $each!(&$r.let_go, LET_GO, |e| e.at),
            $each!(&$r.pauses, PAUSES, |e| e.at),
            $each!(&$r.follows, 15, |e| e.at),
            $each!(&$r.clears, CLEARS, |e| e.at),
            $each!(&$r.read_marks, READ_MARKS, |e| e.at),
            $each!(&$r.merge_sent, 18, |e| e.at),
            $each!(&$r.merge_settled, MERGE_SETTLED, |e| e.at),
            $each!(&$r.cancels, 20, |at| *at),
            $each!(&$r.reopens, REOPENS, |at| *at),
            $each!(&$r.outside_merges, 22, |e| e.at),
            $each!(&$r.releases, 23, |at| *at),
            $each!(&$r.gathered, GATHERED, |e| e.at),
            $each!(&$r.call_progress, CALL_PROGRESS, |e| e.at),
            $each!(&$r.owner_wait_withdrawals, 26, |e| e.at),
            $each!(&$r.slot_holds, 27, |e| e.at),
            $each!(&$r.exchange_releases, EXCHANGE_RELEASES, |e| e.at),
            $each!(&$r.lot_checks, 29, |e| e.at),
        ]
    };
}

/// The latest place of every entry of the records, each list read in turn, without counting and with no iterator
/// chained over the lists, as an unoptimised build pays for each step of a chain at every list after it: the latest of
/// `Records::entry_places`, and refused, as it is, of records held from a place on.
pub(super) fn latest_of_every_entry(r: &Records) -> Option<Seq> {
    /// The latest place of the list's entries.
    fn latest_in<T>(list: &List<T>, at: impl Fn(&T) -> Seq) -> Option<Seq> {
        let mut latest = None;
        for entry in list.tail_from(0) {
            latest = latest.max(Some(at(entry)));
        }
        latest
    }
    let mut latest = None;
    macro_rules! latest_of {
        ($list:expr, $position:expr, $at:expr) => {
            latest = latest.max(latest_in($list, $at))
        };
    }
    let _each: [(); LISTS] = each_list!(r, latest_of);
    latest
}

/// The place of every entry of the records, list by list, read in turn as [`latest_of_every_entry`] reads them: the
/// places `Records::entry_places` gives, in its order.
pub(super) fn every_place(r: &Records) -> Vec<Seq> {
    let mut places = Vec::new();
    macro_rules! places_of {
        ($list:expr, $position:expr, $at:expr) => {
            places.extend($list.tail_from(0).iter().map($at))
        };
    }
    let _each: [(); LISTS] = each_list!(r, places_of);
    places
}

/// Each list of the records as it stands against how far it was read, in the order `Records::entry_places` reads them.
fn tails(r: &Records, read: &[ListRead; LISTS]) -> [Tail; LISTS] {
    macro_rules! tail_of {
        ($list:expr, $position:expr, $at:expr) => {
            tail($list, read[$position].len, $at)
        };
    }
    each_list!(r, tail_of)
}

/// The latest place of the entries added to each list of the records since it was read, read where they stand, without
/// counting and with no copy: none where a list that grew does not go on from where it was read, holding another entry
/// at the last position read, or where a list is shorter than it was, as [`Kept::added`] finds; and none of its own
/// where nothing was added. A list as long as it was read is passed by its length alone, as [`unchanged`] passes the
/// records: a list changes only by entries added at its end or through [`Records::change_in_place`], which empties the
/// index kept.
fn latest_after(r: &Records, read: &[ListRead; LISTS]) -> Option<Option<Seq>> {
    /// The latest place of the list's entries after the first `read.len`, or none where the list does not go on from
    /// them.
    fn of<T>(list: &List<T>, read: ListRead, at: impl Fn(&T) -> Seq) -> Option<Option<Seq>> {
        if list.len() < read.len {
            return None;
        }
        let before = (read.len.checked_sub(1))
            .filter(|&i| i >= list.held_from())
            .map(|i| at(list.at(i)));
        if before != read.last {
            return None;
        }
        let mut latest = None;
        for entry in list.tail_from(read.len) {
            latest = latest.max(Some(at(entry)));
        }
        Some(latest)
    }
    let mut latest = None;
    // Each list in turn, a list as long as it was read passed by its length, with no array of the lists' latest places
    // gathered and gone through after.
    macro_rules! latest_of {
        ($list:expr, $position:expr, $at:expr) => {
            if $list.len() != read[$position].len {
                latest = latest.max(of($list, read[$position], $at)?);
            }
        };
    }
    let _each: [(); LISTS] = each_list!(r, latest_of);
    Some(latest)
}

/// Whether each list of the records has as many entries as it had when it was read, read without counting and with no
/// entry read: then nothing was added since, as a list changes only by entries added at its end or through
/// [`Records::change_in_place`], which empties the index kept, and a list held from a place on counts its positions
/// from its first entry still ([`Records::hold_from`]).
fn unchanged(r: &Records, read: &[ListRead; LISTS]) -> bool {
    macro_rules! len_of {
        ($list:expr, $position:expr, $at:expr) => {
            $list.len() == read[$position].len
        };
    }
    each_list!(r, len_of).iter().all(|same| *same)
}

/// What checking the records finds, worked out the first time a reading asks for it ([`check`]).
pub(crate) struct Checked<'a> {
    kept: &'a OnceLock<Result<(), RecordFault>>,
    records: &'a Records,
    index: &'a Index,
    /// The copies of the records before places kept with the index ([`Kept::befores`]).
    #[cfg(debug_assertions)]
    befores: &'a Befores,
}

impl Checked<'_> {
    /// The first fault of the records, or none.
    pub(crate) fn result(&self) -> &Result<(), RecordFault> {
        self.kept.get_or_init(|| check(self.records, self.index))
    }

    /// The records as they stood before the place, with their index built anew: what [`Records::before`] gives, kept
    /// with the index kept of the records the first time a check asks for it ([`Kept::befores`]). Built with debug
    /// assertions only, for a check.
    #[cfg(debug_assertions)]
    pub(crate) fn copy_before(&self, at: Seq) -> Arc<(Records, Index)> {
        let mut kept = befores(self.befores);
        let copy = kept.entry(at).or_insert_with(|| {
            let copy = self.records.before(at);
            let index = Index::of(&copy);
            Arc::new((copy, index))
        });
        Arc::clone(copy)
    }
}

impl Records {
    /// The place of the latest entry of the records: the latest the index kept of them read, and the latest of the
    /// entries added since, where an index is kept and the records' lists go on from where it read them; the latest of
    /// every entry otherwise. It takes the index as it is kept and brings it up to nothing, so it reads the entries
    /// added since the index was last read, where they stand, and no more than every entry. What the index read is held
    /// to the index built anew at one catch-up in three, built with debug assertions ([`CHECKED_ONE_IN`]), and the
    /// entries before the lengths it read do not change ([`Records::change_in_place`] empties the index), so the latest
    /// of the two is the latest of every entry. New entries out of order, or two at one place, change nothing here: the
    /// latest of every entry is the same. It is for the debug check of a work's next place (crate `work`) and its test.
    #[doc(hidden)]
    pub fn latest_place(&self) -> Option<Seq> {
        let kept = self.kept_index().slot().clone();
        let added = kept.and_then(|kept| Some(kept.index.latest.max(latest_after(self, &kept.lists)?)));
        // default: with no index kept, or lists that do not go on from where it read them, every entry is read.
        added.unwrap_or_else(|| self.entry_places().max())
    }

    /// Reads the records through their index, brought up to them first: `read` is given the index, what checking the
    /// records finds ([`Checked`]), and how many entries bringing the index up read, those added since it was last read,
    /// or every entry where it was built anew. The index is taken out while `read` runs, so a reading within it builds
    /// its own.
    pub(crate) fn with_index<T>(&self, read: impl FnOnce(&Index, &Checked<'_>, u64) -> T) -> T {
        let taken = self.kept_index().slot().take();
        let (kept, caught) = brought_up(taken, self);
        super::count_entries(caught);
        let checked = Checked {
            kept: &kept.checked,
            records: self,
            index: &kept.index,
            #[cfg(debug_assertions)]
            befores: &kept.befores,
        };
        let out = read(&kept.index, &checked, caught);
        *self.kept_index().slot() = Some(kept);
        out
    }

    /// How many rounds of the run began, and how many ended.
    pub fn rounds_of(&self, run: RunId) -> (usize, usize) {
        self.with_index(|index, _, _| {
            // default: a run no round of which began has begun and ended none.
            (index.runs.runs.get(&run)).map_or((0, 0), |at| (at.rounds.len(), at.returns.len()))
        })
    }

    /// The runs that started and have neither finished nor been abandoned, in the order of their names, as the index
    /// kept of the records finds them.
    pub fn open_runs(&self) -> Vec<RunId> {
        self.with_index(|index, _, _| index.runs.open.clone())
    }

    /// Whether the run started and has neither finished nor been abandoned.
    pub fn run_open(&self, run: RunId) -> bool {
        self.with_index(|index, _, _| {
            (index.runs.runs.get(&run))
                .is_some_and(|at| at.start.is_some() && at.finish.is_none() && at.abandoned.is_none())
        })
    }

    /// The number of the round of the run that began at this place, counting from one, as the index kept of the records
    /// finds it among the run's rounds; none where no round of the run began there.
    pub fn round_number(&self, run: RunId, at: Seq) -> Option<usize> {
        self.with_index(|index, _, _| {
            let rounds = &index.runs.runs.get(&run)?.rounds;
            rounds.iter().position(|place| *place == at).map(|i| i + 1)
        })
    }

    /// The first start of the run, where it started: found through the index kept of the records where their check
    /// finds no fault, and so no run started twice, and else by looking through the starts.
    pub fn started_of(&self, run: RunId) -> Option<&Started> {
        self.with_index(|index, checked, _| self.first_start(index, checked, run))
    }

    /// Of the runs of these cells, the one that started latest, with whether it was abandoned and whether it finished,
    /// as the index kept of the records finds them: none where no run of them started.
    pub fn latest_run_of<'c>(&self, cells: impl IntoIterator<Item = &'c CellId>) -> Option<(RunId, bool, bool)> {
        self.latest_run_of_before(cells, None)
    }

    /// The latest run of these cells as the records stood before `before`.
    pub fn latest_run_of_before<'c>(
        &self,
        cells: impl IntoIterator<Item = &'c CellId>,
        before: Option<Seq>,
    ) -> Option<(RunId, bool, bool)> {
        self.with_index(|index, _, _| {
            let runs = super::RunsRead::through(self, index, before);
            (cells.into_iter())
                .filter_map(|cell| runs.runs_of(cell).next_back())
                .max_by_key(|run| run.started.at)
                .map(|run| (run.started.run, run.abandoned, run.finished.is_some()))
        })
    }

    /// The cell's latest run that began a round. A run can be started while its first round waits for a tool result.
    pub fn latest_run_with_round(&self, cell: &CellId) -> Option<RunId> {
        self.with_index(|index, _, _| index.runs.cells.get(cell)?.latest_with_round.map(|(_, run)| run))
    }

    /// The first start of the run ([`Records::started_of`]), read through this index of the records.
    fn first_start(&self, index: &Index, checked: &Checked<'_>, run: RunId) -> Option<&Started> {
        match checked.result() {
            Ok(()) => Some(&self.started[index.runs.runs.get(&run)?.start?]),
            // default: records at fault may start a run twice, and the first start is the one the engine reads; the
            // fault is the check's to name, and nothing here hides it.
            Err(_) => self.started.iter().find(|s| s.run == run),
        }
    }

    /// The latest version of the block the run was told of: the one its first start began from, or one put in to it
    /// since ([`Records::told`]), as the index kept of the records finds them.
    pub fn run_told(&self, run: RunId, block: &BlockId) -> Option<Seq> {
        self.run_told_before(run, block, None)
    }

    /// The latest version the run was told before this place.
    pub fn run_told_before(&self, run: RunId, block: &BlockId, before: Option<Seq>) -> Option<Seq> {
        self.with_index(|index, checked, _| {
            let started = self.first_start(index, checked, run)?;
            if before.is_some_and(|before| started.at >= before) {
                return None;
            }
            // default: a run no version put in names was given none.
            let put_in = index.did.get(&run).map_or(Part::none(), |d| d.put_in.all());
            told_of(self, started, put_in, block, before)
        })
    }

    /// What bears on whether the owner has read the message of the conversation at the place `at` ([`Bearing`]), as the
    /// index kept of the records finds it: no more of the records read for a message of a long work than of a short
    /// one, but the clears of everything, which the engine writes no more.
    pub fn bearing_on(&self, of: &Heard, at: Seq) -> Bearing {
        self.with_index(|index, _, _| index.bearing_on(self, of, at))
    }

    /// The furthest place the clears of everything read up to, which the engine writes no more: every message at or
    /// before it is read by one of them, where nothing later says otherwise.
    pub fn cleared_through(&self) -> Option<Seq> {
        self.with_index(|index, _, _| index.cleared_through(self))
    }

    /// The latest place a person or the outside wrote the block with something in it: of a cell's words, the owner's
    /// latest words to the cell, which read every reply of the cell before them.
    pub fn spoken(&self, block: &BlockId) -> Option<Seq> {
        self.with_index(|index, _, _| index.spoken(block))
    }

    /// The messages of the conversation whose latest mark says they are unread, in the order of the messages: those the
    /// owner's mark makes unread, though what else bears on them may read them.
    pub fn marked_unread(&self) -> Vec<Heard> {
        self.with_index(|index, _, _| index.marked_unread())
    }

    /// Whether the records can be read in the order of their places list by list: each list the index reads, and the
    /// cancels, reopens, merges from outside and releases, is in the order of its entries' places, each run finished
    /// after it started, and none returned after it finished, as the engine writes them ([`Index::orderly`]).
    pub fn orderly(&self) -> bool {
        self.with_index(|index, _, _| index.orderly())
    }

    /// The latest question asked before the place `at`, and the place of the latest answer before it: what says who
    /// wrote a version of a block of answers written from outside at `at` (`context::author_from`). Found by halving the
    /// questions and the answers where each is in the order of its places, as the index kept of the records says,
    /// whatever the other lists are, each found counted as read by its list ([`crate::entries_read`]); and else by reading
    /// both lists whole, every entry counted.
    pub fn asked_and_answered_before(&self, at: Seq) -> (Option<&Questioned>, Option<Seq>) {
        if self.with_index(|index, _, _| index.asked_in_order()) {
            let asked = (self.questions.partition_point(|q| q.at < at).checked_sub(1)).map(|i| &self.questions[i]);
            let answered = (self.answers.partition_point(|a| a.at < at).checked_sub(1)).map(|i| self.answers[i].at);
            return (asked, answered);
        }
        let asked = (self.questions.iter()).filter(|q| q.at < at).max_by_key(|q| q.at);
        let answered = (self.answers.iter()).filter(|a| a.at < at).map(|a| a.at).max();
        (asked, answered)
    }

    /// Where the call had its result, the first recorded, where it has one.
    pub fn done_at(&self, halt: HaltId) -> Option<Seq> {
        self.with_index(|index, _, _| {
            let first = index.halts.get(&halt)?.done?;
            Some(self.done[first].at)
        })
    }

    /// The latest release of a cell, by its name in the records' reading of the flow.
    pub fn last_cell_release(&self, cell: &CellId) -> Option<Seq> {
        self.with_index(|index, _, _| index.cells.get(cell)?.let_go.all().last().copied())
    }

    /// The place of the last resume, including one followed by another pause.
    pub fn resumed_at(&self) -> Option<Seq> {
        self.with_index(|index, _, _| index.resumed)
    }

    /// Where the current stretch of pauses that hold the work began: the first pause after the latest resume that holds
    /// it ([`crate::Pause::counts`]). A person's pause and a pause of a batch hold nothing, and begin no stretch.
    pub fn paused_since(&self) -> Option<Seq> {
        self.with_index(|index, _, _| {
            let pauses = index.pauses();
            let first = pauses.partition_point(|&i| Some(self.pauses[i].at) <= index.resumed);
            let pause = (pauses.iter().skip(first))
                .map(|&i| &self.pauses[i])
                .find(|p| p.counts())?;
            Some(pause.at)
        })
    }

    /// The first version of the block after this place, or its first version where no place is given.
    pub fn next_block_version(&self, block: &BlockId, after: Option<Seq>) -> Option<Seq> {
        self.with_index(|index, _, _| {
            let versions = index.version_places(block, None);
            versions
                .get(versions.partition_point(|v| Some(v.at) <= after))
                .map(|v| v.at)
        })
    }

    /// The first version after this place that could change the block's meaning. The index skips versions that say
    /// nothing under any flow. Whether the version is new input to a cell also depends on the flow and the cell.
    pub fn next_meaning_candidate(&self, block: &BlockId, after: Option<Seq>) -> Option<Seq> {
        self.with_index(|index, _, _| {
            let block = index.blocks.get(block)?;
            let place = |&i: &usize| block.versions[i].at;
            let candidates = block.candidates.all();
            candidates
                .get(candidates.partition_point(|i| Some(place(i)) <= after))
                .map(place)
        })
    }

    /// The place of the block's last write by a person, as the index kept of the records finds it.
    pub fn last_person_write(&self, block: &BlockId) -> Option<Seq> {
        self.with_index(|index, _, _| index.blocks.get(block)?.people.all().last().copied())
    }

    /// The first and last places after `after` where a person changed the block's recorded value to `value`.
    pub fn person_value_change_bounds(&self, block: &BlockId, value: &str, after: Option<Seq>) -> Option<(Seq, Seq)> {
        self.with_index(|index, _, _| {
            let places = index.blocks.get(block)?.value_changes.get(value)?.people.all();
            let first = value_change_after(places, after)?;
            Some((first, *places.last()?))
        })
    }

    /// The next place where a person changed the block's recorded value to `value`.
    pub fn next_person_value_change(&self, block: &BlockId, value: &str, after: Option<Seq>) -> Option<Seq> {
        self.with_index(|index, _, _| {
            let changes = index.blocks.get(block)?.value_changes.get(value)?;
            value_change_after(changes.people.all(), after)
        })
    }

    /// The next place where any writer changed the block's recorded value to `value`.
    pub fn next_value_change(&self, block: &BlockId, value: &str, after: Seq) -> Option<Seq> {
        self.with_index(|index, _, _| {
            let changes = index.blocks.get(block)?.value_changes.get(value)?;
            [changes.people.all(), changes.others.all()]
                .into_iter()
                .filter_map(|writes| value_change_after(writes, Some(after)))
                .min()
        })
    }

    /// The entry that made the halt, the first where two name it, as the index kept of the records finds it.
    pub fn halted_of(&self, halt: HaltId) -> Option<&Halted> {
        self.with_index(|index, _, _| {
            let made = index.halts.get(&halt)?.made?;
            Some(&self.halted[made])
        })
    }

    /// The halts the run made, in the order of the list, as the index kept of the records finds them.
    pub fn halts_of_run(&self, run: RunId) -> Vec<&Halted> {
        self.with_index(|index, _, _| match index.did.get(&run) {
            Some(did) => did.halts.iter().map(|&i| &self.halted[i]).collect(),
            // A run no halt names made none.
            None => Vec::new(),
        })
    }

    /// The first finish of the run, where it finished, as the index kept of the records finds it.
    pub fn finish_of(&self, run: RunId) -> Option<&Finished> {
        self.with_index(|index, _, _| {
            let finish = index.runs.runs.get(&run)?.finish?;
            super::count_entries(1);
            Some(self.finished.at(finish))
        })
    }

    /// The latest finish of a run of the cell before the place, as the index kept of the records finds it: the runs of
    /// a cell that finished are kept in the order of their finishes' places, and are halved at the place. Counted as
    /// read where there is one.
    pub fn last_finish_of_cell(&self, cell: &CellId, before: Seq) -> Option<&Finished> {
        self.with_index(|index, _, _| {
            let finished = &index.runs.cells.get(cell)?.finished;
            let k = finished.partition_point(|f| self.finished.at(f.finish).at < before);
            let last = finished.get(k.checked_sub(1)?)?;
            super::count_entries(1);
            Some(self.finished.at(last.finish))
        })
    }

    /// The versions put in to the run's rounds, in the order of the list, as the index kept of the records finds them.
    pub fn put_in_of(&self, run: RunId) -> Vec<&PutIn> {
        self.with_index(|index, _, _| match index.did.get(&run) {
            Some(did) => did.put_in.iter().map(|&i| &self.put_in[i]).collect(),
            // A run no version put in names was given none.
            None => Vec::new(),
        })
    }

    /// The returns of the run's rounds, in the order of the list, as the index kept of the records finds them.
    pub fn returns_of_run(&self, run: RunId) -> Vec<&Returned> {
        self.with_index(|index, _, _| match index.runs.runs.get(&run) {
            Some(at) => at.returns.iter().map(|&i| &self.returned[i]).collect(),
            // A run no round of which ended has no return.
            None => Vec::new(),
        })
    }

    /// How many of the run's rounds returned before this record place.
    pub fn returns_before(&self, run: RunId, before: Seq) -> usize {
        self.with_index(|index, _, _| {
            let Some(at) = index.runs.runs.get(&run) else {
                return 0;
            };
            // default: without a separate order by place, the returns are already in that order.
            let returns = at.returns_by_place.as_ref().unwrap_or(&at.returns);
            returns.all().partition_point(|&i| self.returned[i].at < before)
        })
    }

    /// The places the run's rounds began at, in the order of the list, as the index kept of the records holds them,
    /// each counted as read.
    pub fn round_places(&self, run: RunId) -> Vec<Seq> {
        self.with_index(|index, _, _| {
            let places: Vec<Seq> = match index.runs.runs.get(&run) {
                Some(at) => at.rounds.iter().copied().collect(),
                // A run no round of which began has none.
                None => Vec::new(),
            };
            super::count_entries(places.len() as u64);
            places
        })
    }

    /// The place the run's round of this number began at, the first being one, as the index kept of the records holds
    /// it, counted as read; none where the run began no round of that number.
    pub fn round_place(&self, run: RunId, number: usize) -> Option<Seq> {
        self.with_index(|index, _, _| {
            let place = index.runs.runs.get(&run)?.rounds.get(number.checked_sub(1)?).copied();
            super::count_entries(u64::from(place.is_some()));
            place
        })
    }

    /// Whether the run was abandoned.
    pub fn run_abandoned(&self, run: RunId) -> bool {
        self.with_index(|index, _, _| (index.runs.runs.get(&run)).is_some_and(|at| at.abandoned.is_some()))
    }

    /// Whether the run finished.
    pub fn run_finished(&self, run: RunId) -> bool {
        self.with_index(|index, _, _| (index.runs.runs.get(&run)).is_some_and(|at| at.finish.is_some()))
    }

    /// The runs, started or not, more of whose rounds began than ended, in the order of their names, as the index kept of
    /// the records finds them.
    pub fn unended_runs(&self) -> Vec<RunId> {
        self.with_index(|index, _, _| index.runs.unended.clone())
    }

    /// Whether an ending round is still under way. Even a round being stopped can have a merge in flight
    /// until its carrier returns.
    pub fn ending_round(&self, ending: &[CellId]) -> bool {
        self.with_index(|index, _, _| {
            index.runs.unended.iter().any(|run| {
                index.runs.runs[run]
                    .start
                    .is_some_and(|i| ending.contains(&self.started[i].cell))
            })
        })
    }

    /// Whether any round of the work began and has not ended, of whatever run, one finished or abandoned among them.
    pub fn any_round_unended(&self) -> bool {
        self.with_index(|index, _, _| !index.runs.unended.is_empty())
    }

    /// Whether a round of this run began and has not ended, whether or not the run has finished or been abandoned.
    pub fn run_unended(&self, run: RunId) -> bool {
        let (began, ended) = self.rounds_of(run);
        began > ended
    }

    /// The run of the cell whose round is under way, where one is: a run of the cell that has neither finished nor been
    /// abandoned and has begun more rounds than have ended. Read of the runs whose rounds are under way, the start of each
    /// counted as read.
    pub fn run_under_way(&self, cell: &CellId) -> Option<RunId> {
        self.with_index(|index, _, _| {
            (index.runs.unended.iter().copied()).find(|run| {
                let at = &index.runs.runs[run];
                let open = at.finish.is_none() && at.abandoned.is_none();
                open && at.start.is_some_and(|i| self.started[i].cell == *cell)
            })
        })
    }

    /// The entries that made the halts that have no result, in the order of the halts' names, as the index kept of the
    /// records keeps them: those under way or waited on, however long the work's history.
    pub fn open_halts(&self) -> Vec<&Halted> {
        self.with_index(|index, _, _| {
            (index.open_halts.iter())
                .filter_map(|halt| Some(&self.halted[index.halts.get(halt)?.made?]))
                .collect()
        })
    }

    /// How many times the call was held, as the index kept of the records counts its holdings.
    pub fn holds(&self, halt: HaltId) -> usize {
        self.with_index(|index, _, _| {
            // default: a call the index names in no holding was never held.
            (index.halts.get(&halt)).map_or(0, |at| at.holdings.len())
        })
    }

    /// Whether the call is held now: it has no result, and the wait its latest holding made has none either, so the
    /// call is not asked again yet. Read through the index kept of the records: the call's latest holding alone.
    pub fn is_held(&self, halt: HaltId) -> bool {
        self.current_holding(halt).is_some()
    }

    /// The latest holding of a call that still waits for it, through the kept index.
    pub fn current_holding(&self, halt: HaltId) -> Option<&Held> {
        self.with_index(|index, _, _| {
            let at = index.halts.get(&halt)?;
            let latest = &self.held[*at.holdings.last()?];
            (at.done.is_none() && index.halts.get(&latest.wait).is_none_or(|w| w.done.is_none())).then_some(latest)
        })
    }

    /// The holdings of the calls held until this wait, in the order of the list, as the index kept of the records finds
    /// them.
    pub fn held_until(&self, wait: HaltId) -> Vec<&Held> {
        self.with_index(|index, _, _| match index.halts.get(&wait) {
            Some(at) => at.held_until.iter().map(|&i| &self.held[i]).collect(),
            // A halt no holding names holds no call.
            None => Vec::new(),
        })
    }

    /// The names of the questions that stand with no answer to their latest version, in the order of the names, as the
    /// index kept of the records keeps them: the latest version of each read.
    pub fn unanswered(&self) -> Vec<&str> {
        self.with_index(|index, _, _| {
            (index.unanswered.keys())
                .filter_map(|name| Some(self.questions[index.questions.get(name.as_str())?.latest].name.as_str()))
                .collect()
        })
    }

    /// The latest version of the question of this name, where it was asked, as the index kept of the records finds it.
    pub fn latest_asked(&self, name: &str) -> Option<&Questioned> {
        self.with_index(|index, _, _| Some(&self.questions[index.questions.get(name)?.latest]))
    }

    /// The question of this name as it stands now, where it was asked, as the index kept of the records finds it: its
    /// latest version and that version's last answer read.
    pub fn standing_of(&self, name: &str) -> Option<Standing<'_>> {
        self.with_index(|index, _, _| {
            let standing = index.questions.get(name)?.standing(self);
            super::count_entries(1 + u64::from(standing.answer.is_some()));
            Some(standing)
        })
    }

    /// Every version of the question of this name, in the order of the list, as the index kept of the records finds them.
    pub fn asked_versions(&self, name: &str) -> Vec<&Questioned> {
        self.with_index(|index, _, _| match index.questions.get(name) {
            Some(question) => question.versions.iter().map(|&i| &self.questions[i]).collect(),
            // A question never asked has no version.
            None => Vec::new(),
        })
    }

    /// The block's latest version, where a person or the outside wrote it, as the index kept of the records finds it:
    /// that one version read; none where a run wrote it, or the block has none.
    pub fn latest_write(&self, block: &BlockId) -> Option<&Written> {
        self.with_index(|index, _, _| match index.blocks.get(block)?.versions.last()?.write {
            WriteAt::Written(i) => Some(&self.written[i]),
            WriteAt::Run(..) => None,
        })
    }

    /// The write of the block by the run that finished at this place, where one did: found by halving the block's
    /// versions the index kept of the records holds, the write read counted.
    pub fn run_write_at(&self, block: &BlockId, at: Seq) -> Option<&Write> {
        self.with_index(|index, _, _| {
            let versions = index.version_places(block, None);
            let first = versions.partition_point(|v| v.at < at);
            (versions.skip(first).iter())
                .take_while(|v| v.at == at)
                .find_map(|v| match v.write {
                    WriteAt::Run(i, j) => Some(&self.finished[i].writes[j]),
                    WriteAt::Written(_) => None,
                })
        })
    }

    /// The write of the block by a person or the outside at this place, where there is one: found by halving the block's
    /// versions the index kept of the records holds.
    pub fn written_at(&self, block: &BlockId, at: Seq) -> Option<&Written> {
        self.with_index(|index, _, _| {
            let versions = index.version_places(block, None);
            let first = versions.partition_point(|v| v.at < at);
            (versions.skip(first).iter())
                .take_while(|v| v.at == at)
                .find_map(|v| match v.write {
                    WriteAt::Written(i) => Some(&self.written[i]),
                    WriteAt::Run(..) => None,
                })
        })
    }
}

fn value_change_after(places: Part<'_, Seq>, after: Option<Seq>) -> Option<Seq> {
    places.get(places.partition_point(|&at| Some(at) <= after)).copied()
}

/// The index taken out of the records brought up to them, with how many entries it read: as it is, with no copy made,
/// where nothing was added since it was read, which the lists' lengths alone say ([`unchanged`]); brought up by the
/// entries added, where nothing it read was found at fault and the new entries let it ([`Kept::catch_up`]); built anew
/// otherwise. Built with debug assertions, an index caught up is held to the one built anew, and its check, where it
/// has one, to the whole check, at the first catch-up after it was built anew and at every third after it
/// ([`CHECKED_ONE_IN`]). An index taken again with nothing added is not: no code changes an entry of the records
/// without emptying the index kept ([`Records::change_in_place`]), so it is the index of the records as they stand. One
/// built anew in this reading is that index already, and is not built a second time to be held to itself. Building it
/// anew is refused of records held from a place on ([`Records::hold_from`]), which no longer hold every entry. The
/// debug check of what a run was told ([`crate::walk::told_and_count`]) reads the records as they stand through the
/// index kept, and the debug check of the next place of a work reads the latest place of the records through it
/// ([`Records::latest_place`]): both rest on this check.
fn brought_up(taken: Option<Arc<Kept>>, records: &Records) -> (Arc<Kept>, u64) {
    // The index built anew, with how many entries it read and that it was not caught up: of every entry, so refused of
    // records that hold their lists from a place on.
    let built_anew = || {
        assert!(
            records.holds_every_entry(),
            "the index of records held from a place on is to be built anew, which reads every entry"
        );
        let (kept, read) = anew(records);
        (kept, read, false)
    };
    let (kept, read, caught_up) = match taken {
        // Nothing added since the index read the records: it is theirs as it is, with nothing worked out.
        Some(kept) if unchanged(records, &kept.lists) => (kept, 0, false),
        Some(kept) => {
            let tails = tails(records, &kept.lists);
            match kept.added(&tails) {
                Some((0, _)) => (kept, 0, false),
                Some(added) if !kept.checked.get().is_some_and(Result::is_err) => {
                    let mut kept = kept;
                    match Arc::make_mut(&mut kept).catch_up(records, &tails, added) {
                        Some(read) => {
                            #[cfg(debug_assertions)]
                            {
                                Arc::make_mut(&mut kept).catch_ups += 1;
                            }
                            (kept, read, true)
                        }
                        None => built_anew(),
                    }
                }
                _ => built_anew(),
            }
        }
        None => built_anew(),
    };
    // Without debug assertions the block is empty, and `caught_up` is still read, so that no build leaves it unused. Of
    // records that hold their lists from a position on, no index can be built anew to hold it to.
    if caught_up && records.holds_every_entry() {
        #[cfg(debug_assertions)]
        if kept.catch_ups % CHECKED_ONE_IN == 1 {
            crate::index::uncounted(|| {
                let whole = Index::of(records);
                assert!(
                    kept.index == whole,
                    "the index brought up to the records differs from the index built anew from them"
                );
                if let Some(checked) = kept.checked.get() {
                    assert!(
                        *checked == check(records, &whole),
                        "the check kept of the records differs from the check of the whole records"
                    );
                }
            });
        }
    }
    (kept, read)
}

/// The index of the records built anew, with how many entries it read: every one.
fn anew(records: &Records) -> (Arc<Kept>, u64) {
    let kept = Kept::of(records);
    let read: u64 = kept.lists.iter().map(|list| list.len as u64).sum();
    (Arc::new(kept), read)
}

impl Kept {
    /// The index of the records built anew from all of them.
    fn of(records: &Records) -> Kept {
        let index = Index::of(records);
        let holding = (index.questions.iter())
            .filter_map(|(name, question)| {
                let standing = question.standing(records);
                standing.holds().then(|| (name.clone(), standing.latest.cell.clone()))
            })
            .collect();
        let lists = tails(records, &[ListRead::default(); LISTS]).map(|list| ListRead {
            len: list.len,
            last: list.places.last().copied(),
        });
        Kept {
            index,
            lists,
            checked: OnceLock::new(),
            holding,
            #[cfg(debug_assertions)]
            befores: Mutex::default(),
            #[cfg(debug_assertions)]
            catch_ups: 0,
        }
    }

    /// How many entries were added to the records since the index was read, `tails` saying where each list stands, and
    /// the latest place among them; none where the lists do not go on from where they were read in order: a list that
    /// no longer goes on from its last entry read, an entry placed at or before one read before or before the one
    /// before it in its list, or two entries at one place.
    fn added(&self, tails: &[Tail; LISTS]) -> Option<(u64, Option<Seq>)> {
        let mut places: BTreeSet<Seq> = BTreeSet::new();
        let mut read = 0u64;
        for (reach, tail) in self.lists.iter().zip(tails) {
            if tail.len < reach.len || tail.before != reach.last {
                return None;
            }
            let mut last = self.index.latest;
            for &at in &tail.places {
                if last.is_some_and(|last| at <= last) || !places.insert(at) {
                    return None;
                }
                last = Some(at);
            }
            read += tail.places.len() as u64;
        }
        Some((read, places.last().copied()))
    }

    /// Brings the index up to the records by the entries `added` after those read ([`Kept::added`]), `tails` saying
    /// where each list stands, and checks those entries; how many it read. A check kept of the records read stands for
    /// the records with the new entries, which are checked alone. None, the index being then half brought up and to be
    /// built anew, where the entries are not those of a work that went on in order, or are at fault, which the whole
    /// check then names: a run started twice or named before it started, a run finished twice or finished and
    /// abandoned, a version put in to or a return of a run that finished before, and any fault of the new entries.
    fn catch_up(
        &mut self,
        records: &Records,
        tails: &[Tail; LISTS],
        (read, latest): (u64, Option<Seq>),
    ) -> Option<u64> {
        let from: [usize; LISTS] = self.lists.map(|list| list.len);
        let r = records;
        let Kept { index, holding, .. } = &mut *self;

        // Where the runs are, and what became of each: their starts, rounds, returns, finishes and abandonings.
        let mut touched: BTreeSet<RunId> = BTreeSet::new();
        for (i, s) in positioned(&r.started, from[STARTED]) {
            let at = index.runs.runs.get_or_default(s.run);
            if *at != RunAt::default() {
                return None;
            }
            at.start = Some(i);
            touched.insert(s.run);
            named(&mut index.runs.cells, &s.cell).runs.push((s.at, s.run));
            named(&mut index.cells, &s.cell);
        }
        for round in r.rounds.tail_from(from[ROUNDS]).iter() {
            let run = index.runs.runs.get_or_default(round.run);
            run.rounds.push(round.at);
            if let Some(start) = run.start {
                let start = r.started.at(start);
                let cell = named(&mut index.runs.cells, &start.cell);
                cell.latest_with_round = cell.latest_with_round.max(Some((start.at, round.run)));
            }
            touched.insert(round.run);
        }
        // A run that finished before these entries is given no return after: one would change what it asked for as its
        // returns were taken.
        let finished_before = |at: &RunAt| at.finish.is_some_and(|finish| finish < from[FINISHED]);
        for (i, returned) in positioned(&r.returned, from[RETURNED]) {
            let at = index.runs.runs.get_or_default(returned.run);
            if finished_before(&*at) {
                return None;
            }
            at.returns.push(i);
            if let Some(by_place) = &mut at.returns_by_place {
                by_place.push(i);
            }
            touched.insert(returned.run);
        }
        let mut finishing: Vec<RunId> = Vec::new();
        for (i, f) in positioned(&r.finished, from[FINISHED]) {
            let at = index.runs.runs.get_or_default(f.run);
            if at.finish.is_some() || at.abandoned.is_some() {
                return None;
            }
            at.finish = Some(i);
            touched.insert(f.run);
            finishing.push(f.run);
        }
        // The records stay orderly where each run that finished now started before and returned nothing after
        // ([`Index::orderly`]): every list went on in order, which bringing the index up asks.
        if index.orderly {
            index.orderly = (finishing.iter()).all(|run| super::run_in_order(r, &index.runs.runs[run]));
        }
        for a in r.abandoned.tail_from(from[ABANDONED]).iter() {
            let at = index.runs.runs.get_or_default(a.run);
            if at.finish.is_some() {
                return None;
            }
            let earliest = at.abandoned.get_or_insert(a.at);
            *earliest = (*earliest).min(a.at);
            touched.insert(a.run);
        }
        for run in &touched {
            let at = &index.runs.runs[run];
            let open = at.start.is_some() && at.finish.is_none() && at.abandoned.is_none();
            let unended = at.rounds.len() > at.returns.len();
            member(&mut index.runs.open, *run, open);
            member(&mut index.runs.unended, *run, unended);
        }
        for &run in &finishing {
            let at = &index.runs.runs[&run];
            let (Some(start), Some(finish)) = (at.start, at.finish) else {
                // A finish of a run that never started is at fault, which the whole check names.
                return None;
            };
            let s = r.started.at(start);
            let cell = named(&mut index.runs.cells, &s.cell);
            cell.ended_here = true;
            // default: the first run of the cell that finished has only its own start to be the latest of.
            let highest = cell.finished.last().map_or(s.at, |last| last.highest.max(s.at));
            cell.finished.push(FinishAt { run, finish, highest });
        }

        // What each run asked and was given, and what became of each halt.
        for (i, c) in positioned(&r.halted, from[HALTED]) {
            index.did.get_or_default(c.run).halts.push(i);
            let halt = index.halts.get_or_default(c.halt);
            halt.made.get_or_insert(i);
            let open = halt.done.is_none();
            member(&mut index.open_halts, c.halt, open);
        }
        for (i, d) in positioned(&r.done, from[DONE]) {
            let halt = index.halts.get_or_default(d.halt);
            if halt.made.is_none() || halt.done.is_some() {
                return None;
            }
            halt.done = Some(i);
            member(&mut index.open_halts, d.halt, false);
        }
        index.update_call_progress(r, from[CALL_PROGRESS], from[FINISHED], from[DONE]);
        for (i, h) in positioned(&r.held, from[HELD]) {
            if !(index.halts.get(&h.halt)).is_some_and(|halt| halt.made.is_some())
                || !(index.halts.get(&h.wait)).is_some_and(|halt| halt.made.is_some())
            {
                return None;
            }
            index.halts.get_or_default(h.wait).held_until.push(i);
            index.halts.get_or_default(h.halt).holdings.push(i);
        }
        for (i, p) in positioned(&r.put_in, from[PUT_IN]) {
            if (index.runs.runs.get(&p.run)).is_some_and(finished_before) {
                return None;
            }
            index.did.get_or_default(p.run).put_in.push(i);
        }
        for (i, h) in positioned(&r.hurried, from[HURRIED]) {
            index.did.get_or_default(h.run).hurried.push(i);
        }

        // The versions of each block: those added come after every version read, and are put in the order of their
        // places, a person's or the outside's before a run's at one place.
        // Each with whether it holds nothing, as its write recorded it, read with the write.
        let mut grown: BTreeMap<&BlockId, Vec<Placed>> = BTreeMap::new();
        for (i, w) in positioned(&r.written, from[WRITTEN]) {
            let block = block_in(&mut index.blocks, &w.block);
            if w.by == Outsider::Person {
                block.people.push(w.at);
            }
            if !w.empty {
                block.spoken = block.spoken.max(Some(w.at));
            }
            block.of_agents |= w.exchange.is_some();
            let version = VersionAt {
                at: w.at,
                write: WriteAt::Written(i),
            };
            grown.entry(&w.block).or_default().push((version, w.empty));
        }
        for (i, f) in positioned(&r.finished, from[FINISHED]) {
            for (j, w) in f.writes.iter().enumerate() {
                block_in(&mut index.blocks, &w.block);
                let version = VersionAt {
                    at: f.at,
                    write: WriteAt::Run(i, j),
                };
                grown.entry(&w.block).or_default().push((version, w.empty));
            }
        }
        for (name, mut versions) in grown {
            versions.sort_by_key(|(v, _)| v.at);
            if let Some(block) = index.blocks.get_mut(name) {
                let from = block.versions.len();
                let empty = (versions.iter().enumerate())
                    .filter(|(_, (_, empty))| *empty)
                    .map(|(k, _)| from + k);
                block.empty.extend(empty);
                // Whether each can give the block a meaning is read against the version before it, the last read for
                // the first of them.
                let over = block.versions.last().map(|v| v.write);
                let writes = versions.iter().map(|(version, _)| version.write);
                block
                    .candidates
                    .extend(super::index_changes(r, over, writes, from, &mut block.value_changes));
                // Where the runs that finished wrote, by the cell of each.
                for (k, (version, _)) in versions.iter().enumerate() {
                    if let Some(cell) = super::writer(r, &index.runs, version.write) {
                        super::wrote(named(&mut index.cells, cell), name, from + k);
                    }
                }
                block.versions.extend(versions.into_iter().map(|(version, _)| version));
            }
        }

        // What each cell keeps of what its runs that finished now did, in the order of their finishes: as the index built
        // anew keeps it of every run that finished.
        let no_did = RunDid::default();
        for &run in &finishing {
            let at = &index.runs.runs[&run];
            let (Some(start), Some(finish)) = (at.start, at.finish) else {
                return None;
            };
            let s = r.started.at(start);
            // default: a run that no halt, version put in or telling names asked for and was given none.
            let did = index.did.get(&run).unwrap_or(&no_did);
            named(&mut index.cells, &s.cell).took(&index.blocks, r, s, r.finished.at(finish), at, did);
        }
        for l in r.let_go.tail_from(from[LET_GO]).iter() {
            named(&mut index.cells, &l.cell).let_go.push(l.at);
        }
        for release in r.exchange_releases.tail_from(from[EXCHANGE_RELEASES]) {
            named(&mut index.exchange_releases, &release.wait.pair).push(release.at);
        }
        for g in r.gathered.tail_from(from[GATHERED]).iter() {
            named(&mut index.cells, &g.cell).gathered.push(g.at);
        }

        // The questions asked or answered now, and the cells they hold the work at.
        let mut asked: BTreeSet<&str> = BTreeSet::new();
        for (i, q) in positioned(&r.questions, from[QUESTIONS]) {
            index.did.get_or_default(q.run).questions.push(i);
            match index.questions.get_mut(q.name.as_str()) {
                Some(question) => question.version(i, r),
                None => {
                    index.questions.insert(q.name.clone(), Entries::first(i));
                }
            }
            asked.insert(q.name.as_str());
        }
        for (i, a) in positioned(&r.answers, from[ANSWERS]) {
            if let Some(question) = index.questions.get_mut(a.question.as_str()) {
                question.answered(i, r);
                asked.insert(a.question.as_str());
            }
        }
        for name in asked {
            if let Some(cell) = holding.remove(name)
                && let Some(cell) = index.cells.get_mut(&cell)
            {
                cell.held.retain(|&i| r.questions.at(i).name != name);
            }
            let Some(question) = index.questions.get(name) else {
                continue;
            };
            let standing = question.standing(r);
            if standing.unanswered() {
                index.unanswered.insert(name.to_string(), ());
            } else {
                index.unanswered.remove(name);
            }
            if standing.holds() {
                let latest = question.latest;
                let cell = named(&mut index.cells, &standing.latest.cell);
                let k = cell.held.partition_point(|&i| r.questions.at(i).name.as_str() < name);
                cell.held.insert(k, latest);
                holding.insert(name.to_string(), standing.latest.cell.clone());
            }
        }
        let pauses_before = index.pauses.len();
        index.pauses.extend(from[PAUSES]..r.pauses.len());
        for k in pauses_before..index.pauses.len() {
            let position = index.pauses[k];
            let pause = r.pauses.at(position);
            if !pause.paused {
                index.resumed = Some(pause.at);
            }
            if super::own_letting_on(r, index.pauses.all(), k) {
                index.own_letting_on = Some(index.pauses[k]);
            }
        }
        // The first answer that a merge request landed: the new answers come after every one read.
        if index.landed.is_none() {
            let new = r.merge_settled.tail_from(from[MERGE_SETTLED]);
            index.landed = new.iter().find(|s| s.landed).map(|s| s.at);
        }

        // The clears of everything and the owner's marks on the messages of the conversation.
        for (i, c) in positioned(&r.clears, from[CLEARS]) {
            if c.reach == Reach::Everything {
                index.everything.push(i);
            }
        }
        for (i, mark) in positioned(&r.read_marks, from[READ_MARKS]) {
            index.mark(r, i, mark);
        }

        // The new entries checked as the whole check checks them, against the index brought up: any fault sends the
        // index to be built anew, whose check names the first fault of the records.
        let started = |run: &RunId| (index.runs.runs.get(run)).is_some_and(|at| at.start.is_some());
        let named = (r.rounds.tail_from(from[ROUNDS]).iter().map(|e| &e.run))
            .chain(r.returned.tail_from(from[RETURNED]).iter().map(|e| &e.run))
            .chain(r.halted.tail_from(from[HALTED]).iter().map(|e| &e.run))
            .chain(r.finished.tail_from(from[FINISHED]).iter().map(|e| &e.run))
            .chain(r.abandoned.tail_from(from[ABANDONED]).iter().map(|e| &e.run))
            .chain(r.put_in.tail_from(from[PUT_IN]).iter().map(|e| &e.run))
            .chain(r.hurried.tail_from(from[HURRIED]).iter().map(|e| &e.run))
            .chain(r.questions.tail_from(from[QUESTIONS]).iter().map(|e| &e.run));
        for run in named {
            if !started(run) {
                return None;
            }
        }
        for run in &touched {
            let at = &index.runs.runs[run];
            if at.returns.len() > at.rounds.len() || super::order_fault(r, at, *run).is_err() {
                return None;
            }
        }
        for f in r.finished.tail_from(from[FINISHED]).iter() {
            let mut blocks = BTreeSet::new();
            if !f.writes.iter().all(|w| blocks.insert(&w.block)) {
                return None;
            }
            let Some(dealt_with) = &f.dealt_with else {
                continue;
            };
            let at = &index.runs.runs[&f.run];
            let basis = at.start.map(|i| &r.started.at(i).basis);
            // default: a run no version put in names was given none.
            let put_in = index.did.get(&f.run).map_or(Part::none(), |d| d.put_in.all());
            let mut named = BTreeSet::new();
            for block in dealt_with {
                let began_with = basis.is_some_and(|b| b.contains_key(block));
                let put_in = (put_in.iter()).any(|&i| &r.put_in.at(i).block == block);
                if !named.insert(block) || (!began_with && !put_in) {
                    return None;
                }
            }
        }
        for p in r.put_in.tail_from(from[PUT_IN]).iter() {
            if put_in_fault(r, index, p).is_err() {
                return None;
            }
        }
        for a in r.answers.tail_from(from[ANSWERS]).iter() {
            // A question's versions are in the order of their places, as the records went on in order.
            let asked = (index.questions.get(a.question.as_str())).is_some_and(|question| {
                let k = (question.versions).partition_point(|&i| r.questions.at(i).at < a.version);
                (question.versions.get(k)).is_some_and(|&i| {
                    let q = r.questions.at(i);
                    q.at == a.version && !q.withdrawn && q.at < a.at
                })
            });
            if !asked {
                return None;
            }
        }
        for (k, reopen) in positioned(&r.reopens, from[REOPENS]) {
            let before = k.checked_sub(1).map(|j| *r.reopens.at(j));
            let cancel = (r.cancels.partition_point(|at| at < reopen).checked_sub(1)).map(|j| r.cancels.at(j));
            if !cancel.is_some_and(|cancel| before.is_none_or(|before| *cancel > before)) {
                return None;
            }
        }
        for c in r.halted.tail_from(from[HALTED]).iter() {
            let waits = (index.halts.get(&c.halt)).is_some_and(|halt| !halt.held_until.is_empty());
            let at = &index.runs.runs[&c.run];
            let finish = at.finish.map(|i| r.finished.at(i).at);
            let ended = finish.into_iter().chain(at.abandoned).any(|at| at < c.at);
            if ended && !waits {
                return None;
            }
        }

        for (reach, tail) in self.lists.iter_mut().zip(tails) {
            reach.len = tail.len;
            if let Some(&last) = tail.places.last() {
                reach.last = Some(last);
            }
        }
        self.index.latest = self.index.latest.max(latest);
        Some(read)
    }
}

/// Puts the name in the list of names in their order, or takes it out, as `is` says.
fn member<T: Ord>(list: &mut Vec<T>, name: T, is: bool) {
    let k = list.partition_point(|other| *other < name);
    let there = list.get(k) == Some(&name);
    if is && !there {
        list.insert(k, name);
    } else if !is && there {
        list.remove(k);
    }
}

/// The block's entry, made where it has none, numbered after every block the index has. Its name is copied only then.
fn block_in<'i>(blocks: &'i mut BTreeMap<BlockId, BlockAt>, block: &BlockId) -> &'i mut BlockAt {
    if !blocks.contains_key(block) {
        let n = blocks.len();
        blocks.insert(
            block.clone(),
            BlockAt {
                n,
                ..BlockAt::default()
            },
        );
    }
    blocks.get_mut(block).expect("made above")
}
