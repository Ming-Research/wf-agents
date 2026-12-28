//! Where each entry of a work's records is, so that the walk reads only the entries it asks for.
//!
//! [`Index::of`] goes through each list of the records once, and through no list inside a loop over another. The index
//! holds positions in the lists, the names of runs, halts, cells, blocks and questions, places, and a few maxima the
//! walk's rules ask for, each worked out along the list it comes from. It holds no reference into the records and
//! nothing of the flow, so that one index serves the records read by any flow. [`Indexed`] pairs it with the records it
//! was built from: it is the one place where a position becomes an entry, and it counts the entries it gives, so that
//! a test can hold that what the walk reads does not grow with a work's history.
//!
//! It also keeps, of each block, the positions of the versions that can give the block a meaning of its own, and, of
//! each cell, those of each block's versions that its runs wrote, so that what is new to a cell and the version a cell
//! last worked from are found without going through the versions of the block one by one. For each block it keeps the
//! places where each value was set, so a check of a wait for that value can find those writes directly.
//!
//! The index's first part, [`Runs`], says where the runs are and what became of each, from five lists alone. A question
//! about the runs and nothing else (whether a round is under way, whether the work began or ended, a cell's latest
//! finish) reads that part alone, through [`RunsRead`], the part of [`Indexed`] that reads the runs: the engine asks
//! some of them for every work at every event.
//!
//! The index is kept with the records between readings ([`KeptIndex`], module `kept`), and each reading brings it up by
//! the entries added since; [`Index::of`] builds it whole where it was not kept, or the records did not go on in order.
//!
//! The same index reads the records as they stood before a place ([`Indexed::before`]), with no copy of them: a list
//! is read up to the place, and what the index works out of the runs that finished is kept with the place of each
//! finish that changed it ([`Rises`], [`Owing`]), so that its value before the place is found, not worked out again.
//! What it keeps as the records stand, the runs open and unended, what a cell is owed and the questions that hold a
//! cell, is read again, or taken back, for the entries at the place or after, and those are counted as read. So a
//! reading as a run began, as what a run was told is read at each of its returns, costs what happened since the run
//! began: it is bounded by how long a run lives, not by the work's history. It reads them, too, with the finish of an
//! open run supposed ([`Indexed::supposing`]), as a return is tried before it is taken.

use std::cell::{Cell, OnceCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;

mod kept;
mod progress;
pub(crate) use progress::CallStep;

pub use kept::KeptIndex;

use crate::flow::{BlockId, CellId};
use crate::list::List;
use crate::meaning::{gives_meaning, says_nothing};
use crate::questions;
use crate::records::{
    self, Bearing, Cause, Finished, HaltId, Halted, Heard, Hurried, OutsideMerge, Outsider, Pause, PutIn, Questioned,
    Reach, ReadMark, RecordFault, Records, Returned, Round, RunId, Seq, Started,
};
use crate::shared::{Part, SharedMap, SharedVec};

thread_local! {
    /// How many entries of records this thread read through their index: those the kept index was brought up by, and
    /// those readings gave through it. What a test of what one more step of a work reads counts, beside the count of one
    /// reading ([`RunsRead::read`]).
    static ENTRIES_READ: Cell<u64> = const { Cell::new(0) };
    /// How many times this thread built an index of whole records ([`Index::of`]), within [`uncounted`] too, unlike the
    /// entries read: what a test of what a reading builds counts, the debug check's builds among them.
    static INDEXES_BUILT: Cell<u64> = const { Cell::new(0) };
}

/// How many entries of records this thread read through their index so far ([`ENTRIES_READ`]).
#[doc(hidden)]
pub fn entries_read() -> u64 {
    ENTRIES_READ.with(Cell::get)
}

/// How many times this thread built an index of whole records so far ([`INDEXES_BUILT`]).
#[doc(hidden)]
pub fn indexes_built() -> u64 {
    INDEXES_BUILT.with(Cell::get)
}

/// Counts entries read through an index on this thread ([`ENTRIES_READ`]), but within [`uncounted`].
pub(crate) fn count_entries(entries: u64) {
    #[cfg(debug_assertions)]
    if UNCOUNTED.with(Cell::get) > 0 {
        return;
    }
    ENTRIES_READ.with(|read| read.set(read.get() + entries));
}

#[cfg(debug_assertions)]
thread_local! {
    /// How many readings that count nothing ([`uncounted`]) this thread is within.
    static UNCOUNTED: Cell<u32> = const { Cell::new(0) };
}

/// What `read` gives, counting nothing it reads ([`ENTRIES_READ`]): what holds the index brought up against the index
/// built anew, a reading against a copy of the records, or a reading of the last entries against the whole lists, reads
/// in it, so that a test counts what the engine's own path reads. It is built only with debug assertions, so that a
/// build without them refuses any use of it outside a debug check.
#[cfg(debug_assertions)]
#[doc(hidden)]
pub fn uncounted<T>(read: impl FnOnce() -> T) -> T {
    /// Leaves the reading that counts nothing as it ends, whether it ends or panics.
    struct Within;
    impl Drop for Within {
        fn drop(&mut self) {
            UNCOUNTED.with(|depth| depth.set(depth.get() - 1));
        }
    }
    UNCOUNTED.with(|depth| depth.set(depth.get() + 1));
    let _within = Within;
    read()
}

/// Whether two maps hold the same entries in the same order, an entry whose value is `nothing` taken as not there: what
/// two indexes' cells are held to, where a cell named with nothing kept of it is no cell. Compared where they stand,
/// with no copy. Public only for its test.
#[doc(hidden)]
pub fn alike_but_nothing<K: PartialEq, V: PartialEq>(a: &BTreeMap<K, V>, b: &BTreeMap<K, V>, nothing: &V) -> bool {
    let something = |(_, value): &(&K, &V)| *value != nothing;
    a.iter().filter(something).eq(b.iter().filter(something))
}

/// Where the entries of one work's records are. What grows with the work is kept in structures a copy shares whole and a
/// change copies only in part ([`crate::shared`]): a copy of the records handed out with a round shares the index, and
/// the next change of either copies the paths it changes, not the index. What does not grow with the work, a map of its
/// cells or of its blocks, the runs open and those under way, is cloned whole.
#[derive(Clone, Debug, Default)]
pub(crate) struct Index {
    /// The latest place of the records' entries.
    latest: Option<Seq>,
    /// Whether the records can be read as they stood before a place through this index ([`Indexed::before`]): each list
    /// the index reads, and each list of the steps a work's history is read back through (its cancels, reopens, merges
    /// from outside and releases), is in the order of its entries' places, each run finished after it started, and none
    /// returned after it finished. The engine writes records so; records that are not are read before a place by a copy
    /// of them, and as they stand by every entry of each list read.
    orderly: bool,
    /// Whether the questions and the answers are each in the order of their places, whatever the other lists are: what
    /// finds the latest question and answer before a place by halving ([`Records::asked_and_answered_before`]).
    asked_in_order: bool,
    /// Where the runs are, and what became of each.
    runs: Runs,
    /// What each run any of the halts, the versions put in and the tellings names was given or asked, by its name.
    did: SharedMap<RunId, RunDid>,
    /// Every cell a start, a letting go or a question names.
    cells: BTreeMap<CellId, CellAt>,
    exchange_releases: BTreeMap<crate::Exchange, SharedVec<Seq>>,
    /// Every block that has a version.
    blocks: BTreeMap<BlockId, BlockAt>,
    /// Every halt the halts, results and holdings name.
    halts: SharedMap<HaltId, HaltAt>,
    /// The halts made that have no result, in the order of their names: those under way, or waited on.
    open_halts: Vec<HaltId>,
    /// Every question, by its name.
    questions: SharedMap<String, questions::Entries>,
    /// The questions that stand with no answer to their latest version, by their names: one leaves once it is answered
    /// or withdrawn, and one asked with no wait and never answered stays.
    unanswered: SharedMap<String, ()>,
    /// The pauses and lettings on, by their positions, in the order of their places.
    pauses: SharedVec<usize>,
    /// The place of the last entry that let the work on, including a batch.
    resumed: Option<Seq>,
    /// The latest of the work's own lettings on, by its position ([`own_letting_on`]).
    own_letting_on: Option<usize>,
    /// The place of the first answer that a merge request the engine sent landed ([`Records::merge_landed`]).
    landed: Option<Seq>,
    /// The clears that read everything written up to their place, the conversation too, by their positions, in the
    /// order of the list: what a message of the conversation is read by ([`Records::bearing_on`]).
    everything: SharedVec<usize>,
    /// Each message of the conversation the owner marked, with the position of its latest mark.
    marks: SharedMap<Heard, usize>,
    /// Each message whose latest mark says it is unread, with the position of that mark: the messages read otherwise
    /// that the owner's mark makes unread.
    marked_unread: SharedMap<Heard, usize>,
    progress: progress::Progress,
}

/// How many entries a copy of a part of the index copies: none of a shared structure, which a copy shares whole, and every
/// entry of a plain one, with what each of its values copies. Each part of the index is taken apart field by field, so
/// that a field added is counted, and a growing part left plain is counted as copied whole.
pub(crate) trait Copies {
    fn copies(&self) -> usize;
}

impl<T> Copies for Vec<T> {
    fn copies(&self) -> usize {
        self.len()
    }
}

impl<K, V: Copies> Copies for BTreeMap<K, V> {
    fn copies(&self) -> usize {
        self.len() + self.values().map(Copies::copies).sum::<usize>()
    }
}

impl<T> Copies for SharedVec<T> {
    fn copies(&self) -> usize {
        0
    }
}

impl<K, V> Copies for SharedMap<K, V> {
    fn copies(&self) -> usize {
        0
    }
}

impl Copies for Index {
    fn copies(&self) -> usize {
        let Index {
            latest: _,
            orderly: _,
            asked_in_order: _,
            runs,
            did,
            cells,
            exchange_releases,
            blocks,
            halts,
            open_halts,
            questions,
            unanswered,
            pauses,
            resumed: _,
            own_letting_on: _,
            landed: _,
            everything,
            marks,
            marked_unread,
            progress: _,
        } = self;
        runs.copies()
            + did.copies()
            + cells.copies()
            + exchange_releases.copies()
            + blocks.copies()
            + halts.copies()
            + open_halts.copies()
            + questions.copies()
            + unanswered.copies()
            + pauses.copies()
            + everything.copies()
            + marks.copies()
            + marked_unread.copies()
    }
}

impl Copies for Runs {
    fn copies(&self) -> usize {
        let Runs {
            runs,
            open,
            unended,
            cells,
        } = self;
        runs.copies() + open.copies() + unended.copies() + cells.copies()
    }
}

impl Copies for CellRuns {
    fn copies(&self) -> usize {
        let CellRuns {
            runs,
            finished,
            ended_here: _,
            latest_with_round: _,
        } = self;
        runs.copies() + finished.copies()
    }
}

impl Copies for CellAt {
    fn copies(&self) -> usize {
        let CellAt {
            let_go,
            gathered,
            forward,
            consumed,
            seen,
            given,
            owed,
            owing,
            unasked,
            held,
            wrote,
            began,
        } = self;
        let_go.copies()
            + gathered.copies()
            + forward.copies()
            + consumed.copies()
            + seen.copies()
            + given.copies()
            + owed.copies()
            + owing.copies()
            + unasked.copies()
            + held.copies()
            + wrote.copies()
            + began.copies()
    }
}

impl Copies for Rises {
    fn copies(&self) -> usize {
        self.0.copies()
    }
}

impl Copies for BlockAt {
    fn copies(&self) -> usize {
        let BlockAt {
            n: _,
            versions,
            people,
            value_changes,
            empty,
            candidates,
            spoken: _,
            of_agents: _,
        } = self;
        versions.copies() + people.copies() + value_changes.copies() + empty.copies() + candidates.copies()
    }
}

/// Where a work's runs are, and what became of each: their starts, rounds, returns, finishes and abandonings. It is the
/// part of the index that says whether a run is open or under way, whether a cell has finished and where a work stands
/// as a whole, built from those five lists alone ([`Runs::of`]), and read alone by a question about the runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Runs {
    /// Every run any of the five lists names, by its name.
    runs: SharedMap<RunId, RunAt>,
    /// The runs that started and neither finished nor were abandoned, in the order of their names.
    open: Vec<RunId>,
    /// The runs more of whose rounds began than ended, started or not, in the order of their names.
    unended: Vec<RunId>,
    /// Every cell a start names, with its runs.
    cells: BTreeMap<CellId, CellRuns>,
}

/// Where the entries of one run that say what became of it are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RunAt {
    /// Its start: the last of the list that names it, which stands for the run.
    start: Option<usize>,
    /// Its finish: the first of the list that names it.
    finish: Option<usize>,
    /// The earliest place it was abandoned at.
    abandoned: Option<Seq>,
    /// The places its rounds began at, in the order of the list.
    rounds: SharedVec<Seq>,
    /// Its returns, in the order of the list.
    returns: SharedVec<usize>,
    /// The same returns by record place, kept apart only where the list has them out of order.
    returns_by_place: Option<SharedVec<usize>>,
}

/// Where the entries of what one run asked and was given are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RunDid {
    /// Its halts, in the order of the list.
    halts: SharedVec<usize>,
    /// The versions put in to it, in the order of the list.
    put_in: SharedVec<usize>,
    /// The tellings to hand in what it has, in the order of the list.
    hurried: SharedVec<usize>,
    /// Its questions, each version of each, its agent's and those the engine asked as it, in the order of the list.
    questions: SharedVec<usize>,
}

/// The runs of one cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct CellRuns {
    /// Its runs, by the start that stands for each, in the order of those starts' places.
    runs: SharedVec<(Seq, RunId)>,
    /// The latest start whose run began at least one round.
    latest_with_round: Option<(Seq, RunId)>,
    /// Its runs that finished, in the order of their finishes' places.
    finished: SharedVec<FinishAt>,
    /// Whether a run that finished has a start of this cell, whichever of its starts stands for it.
    ended_here: bool,
}

/// What the index keeps of one cell beside its runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct CellAt {
    /// The places the owner let it go on at, in order.
    let_go: SharedVec<Seq>,
    /// The places the engine found its gathering long enough at, in order.
    gathered: SharedVec<Seq>,
    /// The latest start of a run of it that finished and had a reason that goes forward.
    forward: Rises,
    /// Of each block, the latest version a run of it that finished dealing with the block was told of.
    consumed: BTreeMap<BlockId, Rises>,
    /// Of each block, the latest version a run of it that finished and was not abandoned was told of.
    seen: BTreeMap<BlockId, Rises>,
    /// Of each set of blocks a run of it began from, the latest start of such a run that finished and was not
    /// abandoned: what a block it did not yet watch had by then, its work had passed.
    began: BTreeMap<BTreeSet<BlockId>, Rises>,
    /// The calls whose results its runs that finished were given: what it is owed no longer.
    given: SharedMap<HaltId, ()>,
    /// The halts its runs asked for as their returns were taken that no run of it that finished was given, by their
    /// positions, in the order of their places.
    owed: Vec<usize>,
    /// Each change of `owed`, in the order of the finishes that made it, so that what the cell was owed before a place
    /// is what it is owed now with the changes from there on taken back.
    owing: SharedVec<Owing>,
    /// Its runs that finished having asked for no call, by the position of each finish, in the order of their finishes:
    /// the list the limit of leaves counts back along, which holds no run that asked, however many lie between.
    unasked: SharedVec<usize>,
    /// The latest versions of the questions that are its and hold the work at it, by their positions, in the order of
    /// the questions' names.
    held: Vec<usize>,
    /// Of each block, the positions among its versions, in order, of those a run of it that finished wrote.
    wrote: BTreeMap<BlockId, SharedVec<usize>>,
}

/// A value of a cell worked out of its runs that finished, each time it rose: the place of the finish that raised it
/// and the value it rose to, in the order of those places. The value now is the last; the value as the records stood
/// before a place is the last raised before it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Rises(SharedVec<(Seq, Seq)>);

impl Rises {
    /// Raises the value to `to` by the finish at the place `at`, later than every finish that raised it before, where
    /// `to` is higher than the value or it has none.
    fn raise(&mut self, at: Seq, to: Seq) {
        if self.0.last().is_none_or(|&(_, now)| to > now) {
            self.0.push((at, to));
        }
    }

    /// The value as the records stood before the place `before`, or now where none is given.
    fn before(&self, before: Option<Seq>) -> Option<Seq> {
        let raised = match before {
            Some(before) => self.0.partition_point(|&(at, _)| at < before),
            None => self.0.len(),
        };
        raised
            .checked_sub(1)
            .and_then(|k| self.0.get(k))
            .map(|&(_, value)| value)
    }
}

/// A change of what a cell is owed, made by the finish of one of its runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Owing {
    /// The place of the finish that made it.
    at: Seq,
    /// The halt, by its position.
    halt: usize,
    /// Whether the cell came to be owed the call, which its run asked for; else it was given the call's result.
    owed: bool,
}

impl CellAt {
    /// Takes in what a run of the cell that finished did, `start` and `finish` being its start and its finish, `run`
    /// what became of it and `did` what it asked and was given: the latest start that goes forward, the versions it
    /// consumed and saw, the calls whose results its start was given, owed no longer, and the calls it asked for as its
    /// returns were taken, after its last round ended, owed where no run of the cell that finished was given them, and
    /// whether it asked for none, which puts it in the list of those that did not. The runs of a cell are taken in in
    /// the order of their finishes.
    fn took(
        &mut self,
        blocks: &BTreeMap<BlockId, BlockAt>,
        records: &Records,
        start: &Started,
        finish: &Finished,
        run: &RunAt,
        did: &RunDid,
    ) {
        if start.because.iter().any(|cause| goes_forward(blocks, cause)) {
            self.forward.raise(finish.at, start.at);
        }
        let told = |block: &BlockId| told_of(records, start, did.put_in.all(), block, None);
        let dealt: Vec<&BlockId> = match &finish.dealt_with {
            Some(named) => named.iter().collect(),
            None => start.basis.keys().collect(),
        };
        for block in dealt {
            if let Some(version) = told(block) {
                raise(&mut self.consumed, block, finish.at, version);
            }
        }
        if run.abandoned.is_none() {
            let watched: BTreeSet<BlockId> = start.basis.keys().cloned().collect();
            self.began.entry(watched).or_default().raise(finish.at, start.at);
            let put_in = did.put_in.iter().map(|&i| &records.put_in.at(i).block);
            for block in start.basis.keys().chain(put_in) {
                if let Some(version) = told(block) {
                    raise(&mut self.seen, block, finish.at, version);
                }
            }
        }
        for cause in &start.because {
            let Cause::Results { halts } = cause else {
                continue;
            };
            for halt in halts {
                if !self.given.insert(*halt, ()) {
                    continue;
                }
                let (left, paid): (Vec<usize>, Vec<usize>) = std::mem::take(&mut self.owed)
                    .into_iter()
                    .partition(|&i| records.halted.at(i).halt != *halt);
                self.owed = left;
                (self.owing).extend(paid.into_iter().map(|halt| Owing {
                    at: finish.at,
                    halt,
                    owed: false,
                }));
            }
        }
        let ended = run.returns.iter().map(|&i| records.returned.at(i).at).max();
        let mut asked = false;
        for &i in did.halts.iter() {
            let c = records.halted.at(i);
            if ended.is_none_or(|e| c.at > e) && c.at < finish.at {
                asked = true;
                if !self.given.contains_key(&c.halt) {
                    let k = self.owed.partition_point(|&j| records.halted.at(j).at < c.at);
                    self.owed.insert(k, i);
                    self.owing.push(Owing {
                        at: finish.at,
                        halt: i,
                        owed: true,
                    });
                }
            }
        }
        if !asked && let Some(position) = run.finish {
            self.unasked.push(position);
        }
    }

    /// The halts the cell was owed as the records stood before the place `before`, by their positions, in the order of
    /// their places: those it is owed now, with each change made by a finish at that place or after taken back.
    fn owed_before(&self, records: &Records, before: Seq) -> Vec<usize> {
        let mut owed = self.owed.clone();
        let from = self.owing.partition_point(|o| o.at < before);
        for o in self.owing.all().skip(from).iter().rev() {
            if o.owed {
                owed.retain(|&i| i != o.halt);
            } else {
                let at = records.halted.at(o.halt).at;
                let k = owed.partition_point(|&j| records.halted.at(j).at < at);
                owed.insert(k, o.halt);
            }
        }
        owed
    }
}

/// A run of a cell that finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FinishAt {
    run: RunId,
    /// The position of its finish.
    finish: usize,
    /// The latest start of this run and of every run of the cell that finished before it.
    highest: Seq,
}

/// The versions of one block.
#[derive(Clone, Debug, Default)]
struct BlockAt {
    /// Its number among the index's blocks: a number no other block of the index has, which a reading keeps what it
    /// worked out of the block's versions by. An index built whole numbers its blocks in the order of their names, one
    /// kept between readings in the order it met them.
    n: usize,
    /// Its versions, in the order of their places; at one place, a person's or the outside's before a run's.
    versions: SharedVec<VersionAt>,
    /// The places of the versions a person wrote, in order: the latest is the last.
    people: SharedVec<Seq>,
    /// The places where a write changed the recorded value, grouped by the value written.
    value_changes: SharedMap<String, ValueChanges>,
    /// The positions among `versions` of those that hold nothing, in order: what a page of the versions that hold
    /// something counts and skips them by ([`Indexed::page_of`]).
    empty: SharedVec<usize>,
    /// The positions among `versions`, in order, of those that can give the block a meaning of its own under some flow
    /// ([`may_give`]); a version at none of them changes nothing in the block's meaning under any flow.
    candidates: SharedVec<usize>,
    /// The latest place a person or the outside wrote the block with something in it: of a cell's words, the owner's
    /// latest words, which read every reply of the cell before them ([`Records::bearing_on`]).
    spoken: Option<Seq>,
    /// Whether it holds other agents' messages to a line: a version of it was written with the two roles of an exchange.
    of_agents: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ValueChanges {
    people: SharedVec<Seq>,
    others: SharedVec<Seq>,
}

impl ValueChanges {
    fn add(&mut self, at: Seq, by: Option<Outsider>) {
        if by == Some(Outsider::Person) {
            self.people.push(at);
        } else {
            self.others.push(at);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct VersionAt {
    pub(crate) at: Seq,
    write: WriteAt,
}

/// Which entry wrote a version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WriteAt {
    /// A person's or the outside's write, by its position.
    Written(usize),
    /// A run's finish, by its position, and the write's among the finish's writes.
    Run(usize, usize),
}

/// What the index keeps of one halt.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct HaltAt {
    /// The entry that made it, by its position, the first where two name it; none where no halt of this name was made.
    made: Option<usize>,
    /// Its first result, by its position, where it has one.
    done: Option<usize>,
    /// The holdings that made it the engine's wait, by their positions, in the order of the list: the calls held until
    /// it has its result.
    held_until: SharedVec<usize>,
    /// The holdings of the call, by their positions, in the order of the list: each time the host could not carry it
    /// out for now.
    holdings: SharedVec<usize>,
}

impl Runs {
    /// Where the runs of these records are: one pass over each of the starts, rounds, returns, finishes and
    /// abandonings, and one over the runs they name.
    pub(crate) fn of(records: &Records) -> Runs {
        let mut runs: BTreeMap<RunId, RunAt> = BTreeMap::new();
        for (i, s) in records.started.tail_from(0).iter().enumerate() {
            runs.entry(s.run).or_default().start = Some(i);
        }
        for r in records.rounds.tail_from(0) {
            runs.entry(r.run).or_default().rounds.push(r.at);
        }
        let returned = records.returned.tail_from(0);
        for (i, r) in returned.iter().enumerate() {
            runs.entry(r.run).or_default().returns.push(i);
        }
        if !in_order(returned, |r| r.at) {
            for run in runs.values_mut() {
                let place = |i: &usize| returned[*i].at;
                if !run.returns.iter().map(place).is_sorted() {
                    let mut by_place: Vec<_> = run.returns.iter().copied().collect();
                    by_place.sort_by_key(place);
                    run.returns_by_place = Some(by_place.into());
                }
            }
        }
        for (i, f) in records.finished.tail_from(0).iter().enumerate() {
            runs.entry(f.run).or_default().finish.get_or_insert(i);
        }
        for a in records.abandoned.tail_from(0) {
            let run = runs.entry(a.run).or_default();
            let earliest = run.abandoned.get_or_insert(a.at);
            *earliest = (*earliest).min(a.at);
        }
        /// The runs of one cell as they are found, before they are put in order.
        #[derive(Default)]
        struct Found {
            runs: Vec<(Seq, RunId)>,
            latest_with_round: Option<(Seq, RunId)>,
            finished: Vec<FinishAt>,
            ended_here: bool,
        }
        let mut cells: BTreeMap<CellId, Found> = BTreeMap::new();
        for s in records.started.tail_from(0) {
            if runs.get(&s.run).is_some_and(|run| run.finish.is_some()) {
                named(&mut cells, &s.cell).ended_here = true;
            }
        }
        let (mut open, mut unended) = (Vec::new(), Vec::new());
        for (&id, run) in &runs {
            if run.rounds.len() > run.returns.len() {
                unended.push(id);
            }
            let Some(start) = run.start else {
                continue;
            };
            let s = records.started.at(start);
            let cell = named(&mut cells, &s.cell);
            cell.runs.push((s.at, id));
            if !run.rounds.is_empty() {
                cell.latest_with_round = cell.latest_with_round.max(Some((s.at, id)));
            }
            match run.finish {
                Some(finish) => cell.finished.push(FinishAt {
                    run: id,
                    finish,
                    highest: s.at,
                }),
                None if run.abandoned.is_none() => open.push(id),
                None => {}
            }
        }
        let cells = (cells.into_iter())
            .map(|(id, mut found)| {
                found.runs.sort_by_key(|(at, _)| *at);
                found.finished.sort_by_key(|f| records.finished.at(f.finish).at);
                let mut highest: Option<Seq> = None;
                for f in &mut found.finished {
                    if let Some(before) = highest {
                        f.highest = f.highest.max(before);
                    }
                    highest = Some(f.highest);
                }
                let runs = CellRuns {
                    runs: found.runs.into(),
                    latest_with_round: found.latest_with_round,
                    finished: found.finished.into(),
                    ended_here: found.ended_here,
                };
                (id, runs)
            })
            .collect();
        Runs {
            runs: runs.into(),
            open,
            unended,
            cells,
        }
    }
}

impl Index {
    /// The index of these records: where the runs are ([`Runs::of`]), then one pass over each other list, and one over
    /// what the passes found.
    pub(crate) fn of(records: &Records) -> Index {
        INDEXES_BUILT.with(|built| built.set(built.get() + 1));
        let mut index = Index {
            latest: kept::latest_of_every_entry(records),
            runs: Runs::of(records),
            ..Index::default()
        };
        let mut did: BTreeMap<RunId, RunDid> = BTreeMap::new();
        let mut halts: BTreeMap<HaltId, HaltAt> = BTreeMap::new();
        for (i, c) in records.halted.tail_from(0).iter().enumerate() {
            did.entry(c.run).or_default().halts.push(i);
            halts.entry(c.halt).or_default().made.get_or_insert(i);
        }
        for (i, d) in records.done.tail_from(0).iter().enumerate() {
            halts.entry(d.halt).or_default().done.get_or_insert(i);
        }
        for (i, h) in records.held.tail_from(0).iter().enumerate() {
            halts.entry(h.wait).or_default().held_until.push(i);
            halts.entry(h.halt).or_default().holdings.push(i);
        }
        for (i, p) in records.put_in.tail_from(0).iter().enumerate() {
            did.entry(p.run).or_default().put_in.push(i);
        }
        for (i, h) in records.hurried.tail_from(0).iter().enumerate() {
            did.entry(h.run).or_default().hurried.push(i);
        }
        for (i, q) in records.questions.tail_from(0).iter().enumerate() {
            did.entry(q.run).or_default().questions.push(i);
        }
        index.did = did.into();
        index.open_halts = (halts.iter())
            .filter(|(_, at)| at.made.is_some() && at.done.is_none())
            .map(|(halt, _)| *halt)
            .collect();
        index.halts = halts.into();
        index.update_call_progress(records, 0, 0, 0);
        // A person's and the outside's writes go in first, then the runs', so that the sort keeps them first at one
        // place, as the walk has always read them.
        // Each version with whether it holds nothing, as its write recorded it, read with the write.
        let mut blocks: BTreeMap<BlockId, Collected> = BTreeMap::new();
        for (i, w) in records.written.tail_from(0).iter().enumerate() {
            let collected = named(&mut blocks, &w.block);
            collected.of_agents |= w.exchange.is_some();
            let version = VersionAt {
                at: w.at,
                write: WriteAt::Written(i),
            };
            collected.versions.push((version, w.empty));
            if w.by == Outsider::Person {
                collected.people.push(w.at);
            }
            if !w.empty {
                collected.spoken = collected.spoken.max(Some(w.at));
            }
        }
        for (i, f) in records.finished.tail_from(0).iter().enumerate() {
            for (j, w) in f.writes.iter().enumerate() {
                let version = VersionAt {
                    at: f.at,
                    write: WriteAt::Run(i, j),
                };
                named(&mut blocks, &w.block).versions.push((version, w.empty));
            }
        }
        index.blocks = (blocks.into_iter().enumerate())
            .map(|(n, (block, collected))| {
                let Collected {
                    mut versions,
                    mut people,
                    spoken,
                    of_agents,
                } = collected;
                versions.sort_by_key(|(v, _)| v.at);
                people.sort();
                let empty: Vec<usize> = (versions.iter().enumerate())
                    .filter(|(_, (_, empty))| *empty)
                    .map(|(k, _)| k)
                    .collect();
                let versions: Vec<VersionAt> = versions.into_iter().map(|(v, _)| v).collect();
                let mut value_changes = SharedMap::default();
                let candidates = index_changes(records, None, versions.iter().map(|v| v.write), 0, &mut value_changes);
                let at = BlockAt {
                    n,
                    versions: versions.into(),
                    people: people.into(),
                    value_changes,
                    empty: empty.into(),
                    candidates: candidates.into(),
                    spoken,
                    of_agents,
                };
                (block, at)
            })
            .collect();
        // Of each cell, where in each block's versions its runs that finished wrote, in the order of the positions.
        for (block, at) in &index.blocks {
            for (k, version) in at.versions.iter().enumerate() {
                if let Some(cell) = writer(records, &index.runs, version.write) {
                    wrote(named(&mut index.cells, cell), block, k);
                }
            }
        }
        // What each cell keeps of what its runs that finished did, read run by run in the order of their finishes: a
        // cell is named by every run that started of it, finished or not.
        for run in index.runs.runs.values() {
            if let Some(start) = run.start {
                named(&mut index.cells, &records.started.at(start).cell);
            }
        }
        let no_did = RunDid::default();
        for (id, runs) in &index.runs.cells {
            let cell = named(&mut index.cells, id);
            for f in runs.finished.iter() {
                let run = &index.runs.runs[&f.run];
                let Some(start) = run.start else {
                    continue;
                };
                // default: a run that no halt, version put in or telling names asked for and was given none.
                let did = index.did.get(&f.run).unwrap_or(&no_did);
                cell.took(
                    &index.blocks,
                    records,
                    records.started.at(start),
                    records.finished.at(f.finish),
                    run,
                    did,
                );
            }
        }
        let mut releases: BTreeMap<crate::Exchange, Vec<Seq>> = BTreeMap::new();
        for release in records.exchange_releases.tail_from(0) {
            named(&mut releases, &release.wait.pair).push(release.at);
        }
        for (pair, mut places) in releases {
            places.sort();
            index.exchange_releases.insert(pair, places.into());
        }
        let mut let_go: BTreeMap<CellId, Vec<Seq>> = BTreeMap::new();
        for l in records.let_go.tail_from(0) {
            named(&mut let_go, &l.cell).push(l.at);
        }
        for (id, mut places) in let_go {
            places.sort();
            named(&mut index.cells, &id).let_go = places.into();
        }
        let mut gathered: BTreeMap<CellId, Vec<Seq>> = BTreeMap::new();
        for g in records.gathered.tail_from(0) {
            named(&mut gathered, &g.cell).push(g.at);
        }
        for (id, mut places) in gathered {
            places.sort();
            named(&mut index.cells, &id).gathered = places.into();
        }
        let mut asked: BTreeMap<String, questions::Entries> = BTreeMap::new();
        let mut unanswered: BTreeMap<String, ()> = BTreeMap::new();
        for (name, question) in questions::entries(records) {
            let standing = question.standing(records);
            if standing.holds() {
                named(&mut index.cells, &standing.latest.cell)
                    .held
                    .push(question.latest);
            }
            if standing.unanswered() {
                unanswered.insert(name.to_owned(), ());
            }
            asked.insert(name.to_owned(), question);
        }
        index.questions = asked.into();
        index.unanswered = unanswered.into();
        let mut pauses: Vec<usize> = (0..records.pauses.len()).collect();
        pauses.sort_by_key(|&i| records.pauses.at(i).at);
        index.pauses = pauses.into();
        index.resumed = index.pauses.all().iter().rev().find_map(|&i| {
            let pause = records.pauses.at(i);
            (!pause.paused).then_some(pause.at)
        });
        index.own_letting_on = (0..index.pauses.len())
            .rev()
            .find(|&k| own_letting_on(records, index.pauses.all(), k))
            .map(|k| index.pauses[k]);
        for (i, c) in records.clears.tail_from(0).iter().enumerate() {
            if c.reach == Reach::Everything {
                index.everything.push(i);
            }
        }
        for (i, mark) in records.read_marks.tail_from(0).iter().enumerate() {
            index.mark(records, i, mark);
        }
        index.landed = (records.merge_settled.tail_from(0).iter())
            .filter(|s| s.landed)
            .map(|s| s.at)
            .min();
        index.orderly = orderly(records, &index);
        index.asked_in_order = asked_in_order(records);
        index
    }

    /// What bears on whether the owner has read the message at the place `at` ([`Bearing`]): every clear of everything
    /// is read, the engine writing none now, and the latest words to a reply's cell and the message's latest mark are
    /// read as kept.
    pub(crate) fn bearing_on(&self, records: &Records, of: &Heard, at: Seq) -> Bearing {
        count_entries(self.everything.len() as u64);
        let cleared = (self.everything.iter())
            .map(|&i| records.clears.at(i))
            .filter(|clear| at <= clear.upto)
            .map(|clear| clear.at)
            .max();
        let spoken = match of {
            Heard::Reply { block, .. } => self.spoken(block),
            Heard::Talk { .. } => None,
        };
        let mark = self.marks.get(of).map(|&i| {
            count_entries(1);
            let mark = records.read_marks.at(i);
            (mark.at, mark.read)
        });
        Bearing { cleared, spoken, mark }
    }

    /// The furthest place the clears of everything read up to: every message at or before it is read by one of them,
    /// where nothing later says otherwise.
    pub(crate) fn cleared_through(&self, records: &Records) -> Option<Seq> {
        count_entries(self.everything.len() as u64);
        (self.everything.iter()).map(|&i| records.clears.at(i).upto).max()
    }

    /// The latest place a person or the outside wrote the block with something in it.
    pub(crate) fn spoken(&self, block: &BlockId) -> Option<Seq> {
        count_entries(1);
        self.blocks.get(block).and_then(|b| b.spoken)
    }

    /// The messages whose latest mark says they are unread, in the order of the messages.
    pub(crate) fn marked_unread(&self) -> Vec<Heard> {
        count_entries(self.marked_unread.len() as u64);
        self.marked_unread.keys().cloned().collect()
    }

    /// Takes the owner's mark at this position of the read marks: the latest of the message's marks where it stands
    /// after every mark of the message taken before.
    pub(crate) fn mark(&mut self, records: &Records, i: usize, mark: &ReadMark) {
        let later = (self.marks.get(&mark.of)).is_none_or(|&before| records.read_marks.at(before).at < mark.at);
        if !later {
            return;
        }
        self.marks.insert(mark.of.clone(), i);
        match mark.read {
            true => {
                self.marked_unread.remove(&mark.of);
            }
            false => {
                self.marked_unread.insert(mark.of.clone(), i);
            }
        }
    }
}

fn of_agents(blocks: &BTreeMap<BlockId, BlockAt>, block: &BlockId) -> bool {
    blocks.get(block).is_some_and(|b| b.of_agents)
}

/// Whether the reason of a run goes forward ([`Cause::forward`]) and so starts the rows of send-backs anew: another
/// agent's message does not, or a message and a send-back would start each other's limits anew without end.
fn goes_forward(blocks: &BTreeMap<BlockId, BlockAt>, cause: &Cause) -> bool {
    cause.forward() && !matches!(cause, Cause::Changed { block, .. } if of_agents(blocks, block))
}

/// Whether the entries of a list are in the order of their places, each after the one before it.
fn in_order<T>(list: &[T], at: impl Fn(&T) -> Seq) -> bool {
    list.windows(2).all(|pair| at(&pair[0]) < at(&pair[1]))
}

/// Whether the questions and the answers are each in the order of their places ([`Index::asked_in_order`]).
fn asked_in_order(r: &Records) -> bool {
    in_order(r.questions.tail_from(0), |e| e.at) && in_order(r.answers.tail_from(0), |e| e.at)
}

/// Whether the records can be read as they stood before a place through their index ([`Index::orderly`]).
fn orderly(r: &Records, index: &Index) -> bool {
    let lists = in_order(r.started.tail_from(0), |e| e.at)
        && in_order(r.rounds.tail_from(0), |e| e.at)
        && in_order(r.returned.tail_from(0), |e| e.at)
        && in_order(r.halted.tail_from(0), |e| e.at)
        && in_order(r.done.tail_from(0), |e| e.at)
        && in_order(r.held.tail_from(0), |e| e.at)
        && in_order(r.finished.tail_from(0), |e| e.at)
        && in_order(r.abandoned.tail_from(0), |e| e.at)
        && in_order(r.put_in.tail_from(0), |e| e.at)
        && in_order(r.hurried.tail_from(0), |e| e.at)
        && in_order(r.written.tail_from(0), |e| e.at)
        && in_order(r.questions.tail_from(0), |e| e.at)
        && in_order(r.answers.tail_from(0), |e| e.at)
        && in_order(r.let_go.tail_from(0), |e| e.at)
        && in_order(r.exchange_releases.tail_from(0), |e| e.at)
        && in_order(r.pauses.tail_from(0), |e| e.at)
        && in_order(r.owner_wait_withdrawals.tail_from(0), |e| e.at)
        && in_order(r.cancels.tail_from(0), |at| *at)
        && in_order(r.reopens.tail_from(0), |at| *at)
        && in_order(r.outside_merges.tail_from(0), |e| e.at)
        && in_order(r.merge_sent.tail_from(0), |e| e.at)
        && in_order(r.merge_settled.tail_from(0), |e| e.at)
        && in_order(r.releases.tail_from(0), |at| *at)
        && in_order(r.gathered.tail_from(0), |e| e.at)
        && in_order(r.slot_holds.tail_from(0), |e| e.at)
        && in_order(r.lot_checks.tail_from(0), |e| e.at);
    lists && (index.runs.runs.values()).all(|run| run_in_order(r, run))
}

/// Whether the run finished after it started, and returned nothing after it finished.
fn run_in_order(r: &Records, run: &RunAt) -> bool {
    let Some(finish) = run.finish.map(|i| r.finished.at(i).at) else {
        return true;
    };
    let started = run.start.is_some_and(|i| r.started.at(i).at < finish);
    started && run.returns.iter().all(|&i| r.returned.at(i).at < finish)
}

impl Index {
    /// The place of the block's latest version a person or the outside wrote, where one did: read back from its latest
    /// version, past those runs wrote after it.
    pub(crate) fn latest_written(&self, block: &BlockId) -> Option<Seq> {
        let versions = &self.blocks.get(block)?.versions;
        (versions.iter().rev())
            .find(|v| matches!(v.write, WriteAt::Written(_)))
            .map(|v| v.at)
    }

    /// The pauses and lettings on, by their positions, in the order of their places; at one place, in the order of the
    /// list.
    pub(crate) fn pauses(&self) -> Part<'_, usize> {
        self.pauses.all()
    }

    /// The latest of the work's own lettings on, by its position ([`own_letting_on`]).
    pub(crate) fn own_letting_on(&self) -> Option<usize> {
        self.own_letting_on
    }

    /// Where the entries of each question are, by its name.
    pub(crate) fn question_entries(&self) -> impl Iterator<Item = &questions::Entries> {
        self.questions.values()
    }

    /// The names of the questions that stand with no answer to their latest version now, in the order of the names.
    pub(crate) fn unanswered_names(&self) -> impl Iterator<Item = &str> {
        self.unanswered.keys().map(String::as_str)
    }

    /// Where the entries of the question of this name are, where it was asked.
    pub(crate) fn question_of(&self, name: &str) -> Option<&questions::Entries> {
        self.questions.get(name)
    }

    /// Whether the records can be read as they stood before a place through this index ([`Index::orderly`]).
    pub(crate) fn orderly(&self) -> bool {
        self.orderly
    }

    /// Whether the questions and the answers are each in the order of their places ([`Index::asked_in_order`]).
    pub(crate) fn asked_in_order(&self) -> bool {
        self.asked_in_order
    }

    /// The places of the block's versions written before the place `before`, or of all of them where none is given,
    /// in the order of the places.
    pub(crate) fn version_places(&self, block: &BlockId, before: Option<Seq>) -> Part<'_, VersionAt> {
        // default: a block with no version has none before any place.
        let all = self.blocks.get(block).map_or(Part::none(), |b| b.versions.all());
        match before {
            Some(before) => all.take(all.partition_point(|v| v.at < before)),
            None => all,
        }
    }
}

/// Whether the pause at this position of the pauses in the order of their places (`in_order`) is a letting on of the
/// work's own: a letting on that lifts a pause written in no batch, or that lifts none (the first, of a work added
/// paused). A letting on lifts the pause just before it, where that is one. Start all, or the owner's switch of a work
/// paused in a batch, let on a pause of every work going on, before the running scope held works back: no letting on
/// of this work as it stood.
pub(crate) fn own_letting_on(records: &Records, in_order: Part<'_, usize>, k: usize) -> bool {
    let pause = records.pauses.at(in_order[k]);
    let lifted = (k.checked_sub(1).map(|j| records.pauses.at(in_order[j]))).filter(|p| p.paused);
    !pause.paused && lifted.is_none_or(|lifted| lifted.batch.is_none())
}

/// Two indexes are alike where they find the same entries: what one keeps of a cell that it finds nothing of is no
/// difference, as such a cell reads as one the index does not name.
impl PartialEq for Index {
    fn eq(&self, other: &Self) -> bool {
        self.latest == other.latest
            && self.orderly == other.orderly
            && self.asked_in_order == other.asked_in_order
            && self.runs == other.runs
            && self.did == other.did
            && alike_but_nothing(&self.cells, &other.cells, &CellAt::default())
            && self.exchange_releases == other.exchange_releases
            && self.blocks == other.blocks
            && self.halts == other.halts
            && self.open_halts == other.open_halts
            && self.questions == other.questions
            && self.unanswered == other.unanswered
            && self.pauses == other.pauses
            && self.resumed == other.resumed
            && self.own_letting_on == other.own_letting_on
            && self.landed == other.landed
            && self.everything == other.everything
            && self.marks == other.marks
            && self.marked_unread == other.marked_unread
            && self.progress == other.progress
    }
}

/// The versions of two blocks are alike where they are the same versions with the same latest a person wrote, whatever
/// number each index gave the block.
impl PartialEq for BlockAt {
    fn eq(&self, other: &Self) -> bool {
        self.versions == other.versions
            && self.people == other.people
            && self.value_changes == other.value_changes
            && self.empty == other.empty
            && self.candidates == other.candidates
            && self.spoken == other.spoken
            && self.of_agents == other.of_agents
    }
}

/// A version as the index is built, with whether it holds nothing as its write recorded it.
type Placed = (VersionAt, bool);

/// What a build of the index collects of one block before it puts its versions in order: its versions, each with whether
/// it holds nothing; the places a person wrote it; and the latest place a person or the outside wrote it with something
/// in it.
#[derive(Default)]
struct Collected {
    versions: Vec<Placed>,
    people: Vec<Seq>,
    spoken: Option<Seq>,
    of_agents: bool,
}

/// The entry of the cell, block or other name, made where it has none. The name is copied only then: the map's entry
/// would take a copy of it for every entry found under it.
fn named<'i, N: Ord + Clone, T: Default>(map: &'i mut BTreeMap<N, T>, name: &N) -> &'i mut T {
    let known = map.contains_key(name);
    if !known {
        map.insert(name.clone(), T::default());
    }
    map.get_mut(name).expect("made above")
}

/// Raises the block's version to this one by the finish at the place `at` ([`Rises::raise`]). The block's name is copied
/// only where it has none.
fn raise(versions: &mut BTreeMap<BlockId, Rises>, block: &BlockId, at: Seq, version: Seq) {
    match versions.get_mut(block) {
        Some(v) => v.raise(at, version),
        None => {
            versions.insert(block.clone(), Rises(SharedVec::from(vec![(at, version)])));
        }
    }
}

/// The version a write recorded, before the walk reads its meaning.
fn raw_of(records: &Records, write: WriteAt) -> Raw<'_> {
    match write {
        WriteAt::Written(i) => {
            let w = records.written.at(i);
            Raw {
                at: w.at,
                by: None,
                outsider: Some(w.by),
                exchange: w.exchange.as_ref(),
                matters: w.matters || w.by == Outsider::Person,
                value: w.value.as_deref(),
                empty: w.empty,
            }
        }
        WriteAt::Run(i, j) => {
            let f = records.finished.at(i);
            let w = &f.writes[j];
            Raw {
                at: f.at,
                by: Some(f.run),
                outsider: None,
                exchange: None,
                matters: !w.meaning_unchanged,
                value: w.value.as_deref(),
                empty: w.empty,
            }
        }
    }
}

/// Whether a version can give its block a meaning of its own under some flow, `over` being the version before it, where
/// there is one: the reading of meaning ([`gives_meaning`]) with its most generous reading of what depends on the flow
/// and on the round that wrote it, that the round saw the meaning only where no run wrote it, and that no entries are
/// added to the block, so that an empty text says nothing only where nothing or an empty one stands before it.
fn may_give(v: &Raw<'_>, over: Option<&Raw<'_>>) -> bool {
    let nothing = says_nothing(v.empty, over.map(|o| o.empty), false);
    gives_meaning(v.value, over.map(|o| o.value), v.matters, v.by.is_none(), nothing)
}

/// Indexes writes that change the recorded value and returns the positions that could give the block a meaning ([`may_give`]).
/// The versions added follow `over`, where there is one, in the order of their places, from position `from` on.
fn index_changes(
    records: &Records,
    over: Option<WriteAt>,
    added: impl IntoIterator<Item = WriteAt>,
    from: usize,
    value_changes: &mut SharedMap<String, ValueChanges>,
) -> Vec<usize> {
    let mut over = over.map(|write| raw_of(records, write));
    let mut candidates = Vec::new();
    for (k, write) in added.into_iter().enumerate() {
        let v = raw_of(records, write);
        if may_give(&v, over.as_ref()) {
            candidates.push(from + k);
        }
        if let Some(value) = v.value
            && over.as_ref().and_then(|before| before.value) != Some(value)
        {
            match value_changes.get_mut(value) {
                Some(changes) => changes.add(v.at, v.outsider),
                None => {
                    let mut changes = ValueChanges::default();
                    changes.add(v.at, v.outsider);
                    value_changes.insert(value.to_owned(), changes);
                }
            }
        }
        over = Some(v);
    }
    candidates
}

/// The cell of the run whose finish wrote the version, where a run did; none for a person's or the outside's write, and
/// for a run no start names, which has no cell.
fn writer<'r>(records: &'r Records, runs: &Runs, write: WriteAt) -> Option<&'r CellId> {
    let WriteAt::Run(i, _) = write else {
        return None;
    };
    let start = runs.runs.get(&records.finished.at(i).run)?.start?;
    Some(&records.started.at(start).cell)
}

/// Adds the position `k` among the block's versions to those the cell's runs that finished wrote ([`CellAt::wrote`]),
/// after every position there. The block's name is copied only where the cell has none of its positions.
fn wrote(cell: &mut CellAt, block: &BlockId, k: usize) {
    match cell.wrote.get_mut(block) {
        Some(positions) => positions.push(k),
        None => {
            cell.wrote.insert(block.clone(), SharedVec::from(vec![k]));
        }
    }
}

/// What the run was told of the block ([`Records::told`]), read from the versions put in to it by their positions, the
/// only ones the index gives it.
fn told_of(
    records: &Records,
    started: &Started,
    put_in: Part<'_, usize>,
    block: &BlockId,
    before: Option<Seq>,
) -> Option<Seq> {
    records::told_of(started, put_in.iter().map(|&i| records.put_in.at(i)), block, before)
}

/// A run, with what the records say became of it.
#[derive(Clone, Copy)]
pub(crate) struct RunView<'a> {
    pub(crate) started: &'a Started,
    /// Its first finish.
    pub(crate) finished: Option<&'a Finished>,
    pub(crate) abandoned: bool,
    /// How many of its rounds began, and how many ended.
    pub(crate) began: usize,
    pub(crate) ended: usize,
}

impl RunView<'_> {
    /// Whether the run has neither finished nor been abandoned.
    pub(crate) fn open(&self) -> bool {
        self.finished.is_none() && !self.abandoned
    }

    /// Whether a round of the run is under way.
    pub(crate) fn under_way(&self) -> bool {
        self.open() && self.began > self.ended
    }

    /// Whether the run is at rest: open, with no round under way.
    pub(crate) fn at_rest(&self) -> bool {
        self.open() && self.began == self.ended
    }
}

/// A run of a cell that finished, with its finish and the latest start of it and of every run of the cell that finished
/// before it.
#[derive(Clone, Copy)]
pub(crate) struct Fin<'a> {
    pub(crate) run: RunView<'a>,
    pub(crate) finish: &'a Finished,
    pub(crate) highest: Seq,
}

/// The versions of one block, as the index finds them.
#[derive(Clone, Copy)]
pub(crate) struct Versions<'a> {
    /// The block's number among the index's blocks.
    pub(crate) n: usize,
    list: Part<'a, VersionAt>,
    /// The positions in `list` of the versions that hold nothing, in order.
    empty: Part<'a, usize>,
    /// The positions in `list` of the versions that can give the block a meaning of its own, in order
    /// ([`BlockAt::candidates`]).
    candidates: Part<'a, usize>,
    /// A version of the block that the finish a reading supposes writes, after every one of the list: the position of
    /// its write among that finish's writes ([`Supposed`]).
    supposed: Option<usize>,
}

impl Versions<'_> {
    /// How many versions the block has.
    pub(crate) fn count(&self) -> usize {
        self.list.len() + usize::from(self.supposed.is_some())
    }
}

/// A version of a block as its write recorded it, before the walk reads its meaning.
#[derive(Clone, Copy)]
pub(crate) struct Raw<'a> {
    /// The place of the entry that wrote it, which names it.
    pub(crate) at: Seq,
    /// The run that wrote it; `None` for a person or the outside.
    pub(crate) by: Option<RunId>,
    /// Which of a person and the outside wrote it, where no run did.
    pub(crate) outsider: Option<Outsider>,
    pub(crate) exchange: Option<&'a crate::Exchange>,
    /// Whether its writer said it changes the block's meaning: a person's write always does.
    pub(crate) matters: bool,
    pub(crate) value: Option<&'a str>,
    pub(crate) empty: bool,
}

/// A finish of a run that is open, which the records do not hold and a reading supposes they do, at the place after
/// every entry of theirs: the walk then reads what the work would do were the run to finish so, with no copy of the
/// records. Nothing but the finish is supposed: what the run asked and was given, and every other entry, is as the
/// records hold it.
#[derive(Clone, Copy)]
pub(crate) struct Supposed<'a> {
    /// The finish.
    pub(crate) finish: &'a Finished,
    /// The start of its run.
    start: &'a Started,
}

/// The records with where their runs are: what a question about the runs alone reads them through, and the part of
/// [`Indexed`] that reads the runs. It reads them as they stand, or as they stood before a place, or with a finish
/// supposed ([`Supposed`]).
pub(crate) struct RunsRead<'a> {
    records: &'a Records,
    runs: &'a Runs,
    /// Whether each list of the records is in the order of its entries' places, as the index found it
    /// ([`Index::orderly`]): then the latest entry of a list is its last.
    orderly: bool,
    /// The place of the first answer that a merge request landed, as the records stand ([`Index::landed`]).
    landed: Option<Seq>,
    /// The place before which the records are read, where they are read as they stood then: no entry at it or after
    /// it is read. Read so only of records the index says can be ([`Index::orderly`]).
    before: Option<Seq>,
    /// The finish supposed, where one is.
    supposed: Option<Supposed<'a>>,
    /// The runs open and those with a round under way, worked out once where the records are read before a place or
    /// with a finish supposed: the index keeps them as the records stand.
    open: OnceCell<Vec<RunId>>,
    unended: OnceCell<Vec<RunId>>,
    /// How many entries it has given.
    read: Cell<u64>,
}

impl<'a> RunsRead<'a> {
    /// These records with where their runs are, and whether they are in order, from the index built from them.
    pub(crate) fn new(records: &'a Records, index: &'a Index) -> Self {
        Self::through(records, index, None)
    }

    pub(crate) fn through(records: &'a Records, index: &'a Index, before: Option<Seq>) -> Self {
        Self {
            records,
            runs: &index.runs,
            orderly: index.orderly,
            landed: index.landed,
            before,
            supposed: None,
            open: OnceCell::new(),
            unended: OnceCell::new(),
            read: Cell::new(0),
        }
    }

    /// The records read, whole: what is read before a place is told by the reads of the index, not by them.
    pub(crate) fn records(&self) -> &'a Records {
        self.records
    }

    /// Whether the run of a lot's check has its share of the verdict on its lot: a verdict recorded for it.
    pub(crate) fn lot_judged(&self, started: &Started) -> bool {
        let verdicts = &self.records.lot_checks;
        // A run's verdict comes after the run started, and the records hold every entry from there on.
        let since = verdicts.after(verdicts.partition_point_held(|c| c.at <= started.at));
        (since
            .iter()
            .take_while(|c| self.before.is_none_or(|before| c.at < before)))
        .any(|c| c.check.run == started.run)
    }

    /// How many entries it has given.
    pub(crate) fn read(&self) -> u64 {
        self.read.get()
    }

    fn note(&self) {
        self.noted(1);
    }

    /// Counts this many entries given, or read to work out what is given.
    fn noted(&self, entries: usize) {
        self.read.set(self.read.get() + entries as u64);
        count_entries(entries as u64);
    }

    /// Whether an entry at this place is read: one before the place the records are read before, where one is.
    fn reads(&self, at: Seq) -> bool {
        self.before.is_none_or(|before| at < before)
    }

    /// How many of the entries of a list in the order of their places are read, each entry's place as `at` gives it.
    fn read_of<T: Clone>(&self, list: Part<'_, T>, at: impl Fn(&T) -> Seq) -> usize {
        match self.before {
            Some(before) => list.partition_point(|e| at(e) < before),
            None => list.len(),
        }
    }

    /// How many of the entries of a list of the records, in the order of their places, are read ([`RunsRead::read_of`]).
    fn read_in<T>(&self, list: &[T], at: impl Fn(&T) -> Seq) -> usize {
        match self.before {
            Some(before) => list.partition_point(|e| at(e) < before),
            None => list.len(),
        }
    }

    /// The run of this name that started.
    pub(crate) fn run(&self, id: RunId) -> Option<RunView<'a>> {
        let at = self.runs.runs.get(&id)?;
        let started = self.records.started.at(at.start?);
        if !self.reads(started.at) {
            return None;
        }
        self.note();
        let supposed = (self.supposed).filter(|s| s.finish.run == id).map(|s| s.finish);
        let finished = (at.finish.map(|i| self.records.finished.at(i))).filter(|f| self.reads(f.at));
        Some(RunView {
            started,
            finished: supposed.or(finished),
            abandoned: at.abandoned.is_some_and(|a| self.reads(a)),
            began: self.read_of(at.rounds.all(), |r| *r),
            ended: self.read_of(at.returns.all(), |&i| self.records.returned.at(i).at),
        })
    }

    /// Every run that started, in the order of their names.
    pub(crate) fn runs(&self) -> impl Iterator<Item = RunView<'a>> + '_ {
        self.runs.runs.keys().filter_map(|&id| self.run(id))
    }

    /// The names of the runs that started and neither finished nor were abandoned, in order: as the index keeps them,
    /// or, read before a place or with a finish supposed, those it keeps with the runs that finished or were abandoned
    /// at the place or after read again, the run supposed to finish left out.
    fn open_list(&self) -> &[RunId] {
        if self.before.is_none() && self.supposed.is_none() {
            return &self.runs.open;
        }
        self.open.get_or_init(|| {
            let r = self.records;
            let finished = r.finished.tail_from(self.read_in(r.finished.tail_from(0), |f| f.at));
            let abandoned = r.abandoned.tail_from(self.read_in(r.abandoned.tail_from(0), |a| a.at));
            let named = (self.runs.open.iter().copied())
                .chain(finished.iter().map(|f| f.run))
                .chain(abandoned.iter().map(|a| a.run));
            let open: BTreeSet<RunId> = named.filter(|&id| self.run(id).is_some_and(|run| run.open())).collect();
            open.into_iter().collect()
        })
    }

    /// The names of the runs, started or not, more of whose rounds began than ended, in order: as the index keeps them,
    /// or, read before a place, those it keeps with the runs a round of which began or ended at the place or after
    /// read again.
    fn unended_list(&self) -> &[RunId] {
        let Some(before) = self.before else {
            return &self.runs.unended;
        };
        self.unended.get_or_init(|| {
            let r = self.records;
            let rounds = r.rounds.tail_from(r.rounds.partition_point(|e| e.at < before));
            let returned = r.returned.tail_from(r.returned.partition_point(|e| e.at < before));
            self.noted(self.runs.unended.len() + rounds.len() + returned.len());
            let named = (self.runs.unended.iter().copied())
                .chain(rounds.iter().map(|e| e.run))
                .chain(returned.iter().map(|e| e.run));
            let unended: BTreeSet<RunId> = named
                .filter(|id| {
                    (self.runs.runs.get(id)).is_some_and(|at| {
                        let began = self.read_of(at.rounds.all(), |r| *r);
                        began > self.read_of(at.returns.all(), |&i| r.returned.at(i).at)
                    })
                })
                .collect();
            unended.into_iter().collect()
        })
    }

    /// The runs that started and neither finished nor were abandoned, in the order of their names.
    pub(crate) fn open(&self) -> impl Iterator<Item = RunView<'a>> + '_ {
        self.open_list().iter().filter_map(|&id| self.run(id))
    }

    /// The runs that started and more of whose rounds began than ended, in the order of their names.
    pub(crate) fn unended(&self) -> impl Iterator<Item = RunView<'a>> + '_ {
        self.unended_list().iter().filter_map(|&id| self.run(id))
    }

    /// Whether some run, started or not, has more rounds begun than ended.
    pub(crate) fn any_unended(&self) -> bool {
        self.note();
        !self.unended_list().is_empty()
    }

    /// The last entry read of a list of the records, in the order of its places, each entry's place as `at` gives it:
    /// as the records stand, its last; before a place, found by halving it, as a list the index finds orderly is.
    pub(crate) fn last_read<T>(&self, list: &'a List<T>, at: impl Fn(&T) -> Seq) -> Option<&'a T> {
        self.note();
        let read = match self.before {
            Some(before) => list.partition_point(|e| at(e) < before),
            None => list.len(),
        };
        read.checked_sub(1).map(|last| list.at(last))
    }

    /// The cancel that stands among the entries read ([`Records::cancelled`]): the latest cancel, where no reopen read
    /// came after it, read from the last of each list.
    pub(crate) fn cancelled(&self) -> Option<Seq> {
        if !self.orderly {
            return crate::records::cancelled_of(self.records);
        }
        let cancel = *self.last_read(&self.records.cancels, |at| *at)?;
        let reopened = (self.last_read(&self.records.reopens, |at| *at)).is_some_and(|at| *at > cancel);
        (!reopened).then_some(cancel)
    }

    /// The merge outside the engine that stands among the entries read ([`Records::merged_outside`]): the last.
    pub(crate) fn merged_outside(&self) -> Option<&'a OutsideMerge> {
        if !self.orderly {
            return crate::records::merged_outside_of(self.records);
        }
        self.last_read(&self.records.outside_merges, |e| e.at)
    }

    /// Where a merge request the engine sent landed, among the entries read ([`Records::merge_landed`]): the first
    /// answer that it landed, which the index keeps. A pull request merges once, so the answer that landed before the
    /// place is the first of all.
    pub(crate) fn merge_landed(&self) -> Option<Seq> {
        self.note();
        self.landed.filter(|&at| self.reads(at))
    }

    /// When what the work held outside was let go among the entries read, where it was since the latest reopen read
    /// ([`Records::released`]): the last release, where no reopen read came after it.
    pub(crate) fn released(&self) -> Option<Seq> {
        if !self.orderly {
            return crate::records::released_of(self.records);
        }
        let reopened = self.last_read(&self.records.reopens, |at| *at).copied();
        let release = *self.last_read(&self.records.releases, |at| *at)?;
        reopened.is_none_or(|reopened| release > reopened).then_some(release)
    }

    /// Where a person stopped the work from outside, among the entries read ([`Records::stopped`]): the cancel that
    /// stands, or the merge outside the engine, whichever is the latest.
    pub(crate) fn stopped(&self) -> Option<Seq> {
        let outside = self.merged_outside().map(|e| e.at);
        self.cancelled().max(outside)
    }

    /// The latest round read that began, as the index finds the rounds in the order of their places.
    pub(crate) fn latest_round(&self) -> Option<&'a Round> {
        self.last_read(&self.records.rounds, |round| round.at)
    }

    /// The place of the run's return of this number among its returns read, counted from none, in the order of their
    /// places; none where it has no such return read.
    pub(crate) fn return_place(&self, run: RunId, k: usize) -> Option<Seq> {
        let returns = self.runs.runs.get(&run)?.returns.all();
        let read = returns.take(self.read_of(returns, |&i| self.records.returned.at(i).at));
        self.note();
        read.get(k).map(|&i| self.records.returned.at(i).at)
    }

    /// The cell's runs, where a start names it.
    fn cell_runs(&self, cell: &CellId) -> Option<&'a CellRuns> {
        self.runs.cells.get(cell)
    }

    /// The runs of the cell that finished, in the order of their finishes, as far as they are read.
    fn finished_read(&self, cell: &CellId) -> Part<'a, FinishAt> {
        // default: a cell no start names has no finishes.
        let all = self.cell_runs(cell).map_or(Part::none(), |c| c.finished.all());
        all.take(self.read_of(all, |f| self.records.finished.at(f.finish).at))
    }

    /// The finish supposed, where it is of a run of the cell.
    fn supposed_of(&self, cell: &CellId) -> Option<Supposed<'a>> {
        self.supposed.filter(|s| &s.start.cell == cell)
    }

    /// The runs of the cell, in the order of their starts.
    pub(crate) fn runs_of(&self, cell: &CellId) -> impl DoubleEndedIterator<Item = RunView<'a>> + '_ {
        // default: a cell no start names has no runs.
        let all = self.cell_runs(cell).map_or(Part::none(), |c| c.runs.all());
        let runs = all.take(self.read_of(all, |(at, _)| *at));
        runs.iter().filter_map(|&(_, id)| self.run(id))
    }

    /// The runs of the cell that finished, in the order of their finishes: the finish supposed last, where it is of the
    /// cell.
    pub(crate) fn finished_of(&self, cell: &CellId) -> impl DoubleEndedIterator<Item = Fin<'a>> + '_ {
        let finished = self.finished_read(cell);
        let supposed = self.supposed_of(cell).and_then(|s| {
            // default: the first run of the cell that finished has only its own start to be the latest of.
            let highest = finished.last().map_or(s.start.at, |last| last.highest.max(s.start.at));
            Some(Fin {
                run: self.run(s.start.run)?,
                finish: s.finish,
                highest,
            })
        });
        let read = finished.iter().filter_map(|f| {
            Some(Fin {
                run: self.run(f.run)?,
                finish: self.records.finished.at(f.finish),
                highest: f.highest,
            })
        });
        read.chain(supposed)
    }

    /// Whether a run of the cell finished.
    pub(crate) fn has_finished(&self, cell: &CellId) -> bool {
        self.note();
        !self.finished_read(cell).is_empty() || self.supposed_of(cell).is_some()
    }

    /// Whether a run that finished has a start of the cell, whichever of its starts stands for it. Read before a place,
    /// of records no run of which started twice, it is whether a run of the cell finished.
    pub(crate) fn ended_here(&self, cell: &CellId) -> bool {
        self.note();
        let ended = match self.before {
            Some(_) => !self.finished_read(cell).is_empty(),
            None => self.cell_runs(cell).is_some_and(|c| c.ended_here),
        };
        ended || self.supposed_of(cell).is_some()
    }

    fn run_at(&self, run: RunId) -> Option<&'a RunAt> {
        self.runs.runs.get(&run)
    }

    /// The place the run's latest round began at.
    pub(crate) fn last_round(&self, run: RunId) -> Option<Seq> {
        self.note();
        let rounds = self.run_at(run)?.rounds.all();
        rounds.take(self.read_of(rounds, |r| *r)).iter().max().copied()
    }

    /// The run's return at the latest place, the last of the list where two share it.
    pub(crate) fn last_return(&self, run: RunId) -> Option<&'a Returned> {
        self.note();
        let returns = self.run_at(run)?.returns.all();
        let read = returns.take(self.read_of(returns, |&i| self.records.returned.at(i).at));
        read.iter().map(|&i| self.records.returned.at(i)).max_by_key(|r| r.at)
    }
}

/// The records with their index: what the walk reads them through. It reads the runs as [`RunsRead`] does, through the
/// one it holds, which counts every entry either gives; and, as that one does, it reads the records as they stand, as
/// they stood before a place ([`Indexed::before`]) or with a finish supposed ([`Indexed::supposing`]).
pub(crate) struct Indexed<'a> {
    runs: RunsRead<'a>,
    index: &'a Index,
    /// Read before a place, what is read of the questions asked, withdrawn or answered at the place or after, worked out
    /// once.
    questions_since: OnceCell<Since>,
}

/// The questions asked, asked anew, withdrawn or answered at a place or after it, as they stood before it. It holds
/// copies of their names, few as they are, so that what holds it reads the records for as long as any reading of them.
struct Since {
    /// Their names.
    named: BTreeSet<String>,
    /// The latest versions before the place of those of them that then held the work at a cell, by their positions, by
    /// the cell, with their names.
    holding: BTreeMap<CellId, Vec<(String, usize)>>,
}

/// What reads the runs alone reads them in the index as in [`Runs`] alone, so that a question about the runs, such as
/// how a work ended, is one function whether the walk asks it or the engine does.
impl<'a> Deref for Indexed<'a> {
    type Target = RunsRead<'a>;

    fn deref(&self) -> &RunsRead<'a> {
        &self.runs
    }
}

impl<'a> Indexed<'a> {
    /// These records with the index built from them.
    pub(crate) fn new(records: &'a Records, index: &'a Index) -> Self {
        Self {
            runs: RunsRead::new(records, index),
            index,
            questions_since: OnceCell::new(),
        }
    }

    /// These records, a copy of others with only their entries before a place, with the index built from them: each of
    /// their entries counts as given, as making the copy read it.
    pub(crate) fn copied(records: &'a Records, index: &'a Index) -> Self {
        let indexed = Indexed::new(records, index);
        indexed.runs.noted(records.entry_places().count());
        indexed
    }

    /// These records as they stood before the place `before`, read through the index built from them as they stand,
    /// which says they can be ([`Index::orderly`]), and which their check finds no fault in: what a reading of a copy of
    /// the records with only the entries before the place reads ([`Records::before`]), with no copy.
    pub(crate) fn before(records: &'a Records, index: &'a Index, before: Seq) -> Self {
        debug_assert!(
            index.orderly,
            "only records the index finds orderly are read before a place"
        );
        let mut indexed = Indexed::new(records, index);
        indexed.runs.before = Some(before);
        indexed
    }

    /// These records with the run finishing as `finish` says, at the place after every entry of theirs, read through the
    /// index built from them, which finds the run open: what a reading of a copy of the records with the finish added
    /// reads, with no copy. None where the run did not start.
    pub(crate) fn supposing(records: &'a Records, index: &'a Index, finish: &'a Finished) -> Option<Self> {
        let start = records.started.at(index.runs.runs.get(&finish.run)?.start?);
        let mut indexed = Indexed::new(records, index);
        indexed.runs.supposed = Some(Supposed { finish, start });
        Some(indexed)
    }

    /// The place the next entry of the records would take: one after the latest of every entry's.
    pub(crate) fn next_place(&self) -> Seq {
        // default: records with no entry give place 0, which is the first place.
        self.index.latest.map_or(Seq(0), |latest| Seq(latest.0 + 1))
    }

    fn cell(&self, cell: &CellId) -> Option<&'a CellAt> {
        self.index.cells.get(cell)
    }

    /// The finish supposed, where it is of a run of the cell, with what its run asked and was given.
    fn supposed_did(&self, cell: &CellId) -> Option<(Supposed<'a>, Part<'a, usize>)> {
        let s = self.supposed_of(cell)?;
        Some((s, self.of_run(s.start.run, |r| r.put_in.all())))
    }

    /// Every cell the records name, in the order of their names. Read only of the records as they stand.
    pub(crate) fn cells(&self) -> impl Iterator<Item = &'a CellId> + '_ {
        debug_assert!(self.before.is_none(), "the cells are read only as the records stand");
        self.index.cells.keys().inspect(|_| self.note())
    }

    /// The places the owner let the cell go on at, in order.
    pub(crate) fn lettings_go(&self, cell: &CellId) -> Part<'a, Seq> {
        self.note();
        // default: a cell no start, letting go or question names was never let go on.
        let all = self.cell(cell).map_or(Part::none(), |c| c.let_go.all());
        all.take(self.read_of(all, |at| *at))
    }

    /// A release names the pair, independent of the cell that now takes the input.
    pub(crate) fn exchange_release(&self, pair: &crate::Exchange) -> Option<Seq> {
        self.note();
        let all = self.index.exchange_releases.get(pair)?.all();
        all.take(self.read_of(all, |at| *at)).last().copied()
    }

    /// The place the owner last let the cell go on at.
    pub(crate) fn let_go(&self, cell: &CellId) -> Option<Seq> {
        self.lettings_go(cell).last().copied()
    }

    /// The runs of the cell that finished having asked for no call, in the order of their finishes: the finish supposed
    /// last, where it is of the cell and its run asked for none. A run that asked is not in the list, so that reading
    /// back along it reads each run it gives once, however many that asked lie between.
    pub(crate) fn unasked_of(&self, cell: &CellId) -> impl DoubleEndedIterator<Item = RunView<'a>> + '_ {
        // default: a cell no start names has no runs that asked for no call.
        let all = self.cell(cell).map_or(Part::none(), |c| c.unasked.all());
        let read = all.take(self.read_of(all, |&i| self.records.finished.at(i).at));
        let supposed = (self.supposed_of(cell))
            .filter(|s| {
                let ended = self.last_return(s.start.run).map(|r| r.at);
                !self
                    .halts_of(s.start.run)
                    .any(|c| ended.is_none_or(|e| c.at > e) && c.at < s.finish.at)
            })
            .and_then(|s| self.run(s.start.run));
        let read = read.iter().filter_map(|&i| self.run(self.records.finished.at(i).run));
        read.chain(supposed)
    }

    /// The place the engine last found the cell's gathering long enough at.
    pub(crate) fn gathered(&self, cell: &CellId) -> Option<Seq> {
        self.note();
        // default: a cell no start, letting go, gathering or question names never gathered.
        let all = self.cell(cell).map_or(Part::none(), |c| c.gathered.all());
        all.take(self.read_of(all, |at| *at)).last().copied()
    }

    /// Whether the reason of a run goes forward, as [`goes_forward`] says.
    pub(crate) fn goes_forward(&self, cause: &Cause) -> bool {
        self.note();
        goes_forward(&self.index.blocks, cause)
    }

    /// The latest start of a run of the cell that finished and had a reason that goes forward.
    pub(crate) fn forward(&self, cell: &CellId) -> Option<Seq> {
        self.note();
        let kept = self.cell(cell).and_then(|c| c.forward.before(self.before));
        let supposed = (self.supposed_of(cell))
            .filter(|s| {
                s.start
                    .because
                    .iter()
                    .any(|cause| goes_forward(&self.index.blocks, cause))
            })
            .map(|s| s.start.at);
        kept.max(supposed)
    }

    /// The latest version of the block a run of the cell that finished dealing with it was told of.
    pub(crate) fn consumed(&self, cell: &CellId, block: &BlockId) -> Option<Seq> {
        self.note();
        let kept = self.cell(cell).and_then(|c| c.consumed.get(block)?.before(self.before));
        let supposed = self.supposed_did(cell).and_then(|(s, put_in)| {
            let dealt = match &s.finish.dealt_with {
                Some(named) => named.contains(block),
                None => s.start.basis.contains_key(block),
            };
            if !dealt {
                return None;
            }
            told_of(self.records, s.start, put_in, block, None)
        });
        kept.max(supposed)
    }

    /// The latest version of the block a run of the cell that finished and was not abandoned was told of.
    pub(crate) fn seen(&self, cell: &CellId, block: &BlockId) -> Option<Seq> {
        self.note();
        let kept = self.cell(cell).and_then(|c| c.seen.get(block)?.before(self.before));
        let supposed = self.supposed_did(cell).and_then(|(s, put_in)| {
            let given =
                s.start.basis.contains_key(block) || put_in.iter().any(|&i| &self.records.put_in.at(i).block == block);
            if !given {
                return None;
            }
            told_of(self.records, s.start, put_in, block, None)
        });
        kept.max(supposed)
    }

    /// The latest version of the block written before the latest run of the cell began that finished, was not abandoned
    /// and did not hold the block among its own.
    pub(crate) fn passed_unwatched(&self, cell: &CellId, block: &BlockId) -> Option<Seq> {
        self.note();
        let kept = (self.cell(cell).into_iter())
            .flat_map(|c| c.began.iter())
            .filter(|(watched, _)| !watched.contains(block))
            .filter_map(|(_, starts)| starts.before(self.before))
            .max();
        let supposed = (self.supposed_of(cell))
            .filter(|s| !s.start.basis.contains_key(block))
            .map(|s| s.start.at);
        let began = kept.max(supposed)?;
        self.index.version_places(block, Some(began)).last().map(|v| v.at)
    }

    /// The halts the cell's runs asked for as their returns were taken that no run of it that finished was given, in
    /// the order of their places.
    pub(crate) fn owed(&self, cell: &CellId) -> Vec<&'a Halted> {
        let halted = |i: usize| {
            self.note();
            self.records.halted.at(i)
        };
        let Some(at) = self.cell(cell) else {
            return Vec::new();
        };
        let mut owed: Vec<usize> = match self.before {
            Some(before) => {
                // Each change taken back is read.
                self.noted(at.owing.len() - at.owing.partition_point(|o| o.at < before));
                at.owed_before(self.records, before)
            }
            None => at.owed.clone(),
        };
        if let Some((s, _)) = self.supposed_did(cell) {
            // What the run supposed to finish takes in, as a run that finished does ([`CellAt::took`]).
            let given: BTreeSet<HaltId> = (s.start.because.iter())
                .flat_map(|cause| match cause {
                    Cause::Results { halts } => halts.as_slice(),
                    _ => &[][..],
                })
                .copied()
                .collect();
            owed.retain(|&i| !given.contains(&self.records.halted.at(i).halt));
            let ended = self.last_return(s.start.run).map(|r| r.at);
            for &i in self.of_run(s.start.run, |r| r.halts.all()).iter() {
                let c = self.records.halted.at(i);
                let asked = ended.is_none_or(|e| c.at > e) && c.at < s.finish.at;
                if asked && !at.given.contains_key(&c.halt) && !given.contains(&c.halt) {
                    let k = owed.partition_point(|&j| self.records.halted.at(j).at < c.at);
                    owed.insert(k, i);
                }
            }
        }
        owed.into_iter().map(halted).collect()
    }

    /// The questions asked, asked anew, withdrawn or answered at the place the records are read before or after it, as
    /// they stood before it ([`Since`]).
    fn questions_since(&self, before: Seq) -> &Since {
        self.questions_since.get_or_init(|| {
            let r = self.records;
            let asked = r.questions.tail_from(r.questions.partition_point(|q| q.at < before));
            let answered = r.answers.tail_from(r.answers.partition_point(|a| a.at < before));
            self.noted(asked.len() + answered.len());
            let named: BTreeSet<&str> = (asked.iter().map(|q| q.name.as_str()))
                .chain(answered.iter().map(|a| a.question.as_str()))
                .collect();
            let mut holding: BTreeMap<CellId, Vec<(String, usize)>> = BTreeMap::new();
            for (name, question) in named
                .iter()
                .filter_map(|name| Some((*name, self.index.questions.get(*name)?)))
            {
                let Some(standing) = question.standing_before(r, before) else {
                    continue;
                };
                if standing.holds() {
                    let latest =
                        question.versions[question.versions.partition_point(|&i| r.questions.at(i).at < before) - 1];
                    let cell = holding.entry(standing.latest.cell.clone()).or_default();
                    cell.push((name.to_string(), latest));
                }
            }
            Since {
                named: named.into_iter().map(str::to_string).collect(),
                holding,
            }
        })
    }

    /// The latest versions of the questions that are the cell's and hold the work at it, in the order of their names.
    pub(crate) fn held(&self, cell: &CellId) -> Vec<&'a Questioned> {
        // default: a cell no start, letting go or question names is held by no question.
        let kept: &'a [usize] = self.cell(cell).map_or(&[][..], |c| c.held.as_slice());
        let questions = &self.records.questions;
        let held: Vec<usize> = match self.before {
            None => kept.to_vec(),
            Some(before) => {
                let since = self.questions_since(before);
                let mut held: Vec<(&str, usize)> = (kept.iter())
                    .map(|&i| (questions.at(i).name.as_str(), i))
                    .filter(|(name, _)| !since.named.contains(*name))
                    .collect();
                let then = since.holding.get(cell).into_iter().flatten();
                held.extend(then.map(|(name, i)| (name.as_str(), *i)));
                held.sort();
                held.into_iter().map(|(_, i)| i).collect()
            }
        };
        (held.into_iter())
            .map(|i| {
                self.note();
                questions.at(i)
            })
            .collect()
    }

    /// The question of this name as it stands, where it was asked.
    pub(crate) fn question(&self, name: &str) -> Option<questions::Standing<'a>> {
        self.note();
        let question = self.index.questions.get(name)?;
        match self.before {
            Some(before) => question.standing_before(self.records, before),
            None => Some(question.standing(self.records)),
        }
    }

    /// Every question that stands with no answer to its latest version, as it stands, by its name, in the order of the
    /// names: those the index keeps as not answered now, and, read before a place, those asked or answered since it,
    /// each as it stood then ([`Indexed::questions_since`]). So what is read grows with the questions not answered and
    /// the entries since the place, not with every question the work asked.
    pub(crate) fn unanswered_questions(&self) -> Vec<(&'a str, questions::Standing<'a>)> {
        let mut names: BTreeSet<String> = self.index.unanswered.keys().cloned().collect();
        if let Some(before) = self.before {
            names.extend(self.questions_since(before).named.iter().cloned());
        }
        (names.iter())
            .filter_map(|name| {
                let standing = self.question(name)?;
                standing
                    .unanswered()
                    .then_some((standing.latest.name.as_str(), standing))
            })
            .collect()
    }

    /// Whether the halt has a result.
    pub(crate) fn done(&self, halt: HaltId) -> bool {
        self.note();
        (self.index.halts.get(&halt))
            .and_then(|h| h.done)
            .is_some_and(|i| self.reads(self.records.done.at(i).at))
    }

    /// One of the lists the index keeps of what the run asked and was given, as far as it is read.
    fn of_run(&self, run: RunId, list: impl FnOnce(&'a RunDid) -> Part<'a, usize>) -> Part<'a, usize> {
        // default: a run no list names has no halts, versions put in or tellings to hand in what it has.
        self.index.did.get(&run).map_or(Part::none(), list)
    }

    /// The positions of the entries of one of the lists the index keeps of what the run asked and was given that are
    /// read, `at` giving the place of the entry at a position of the records' list.
    fn did_read(
        &self,
        run: RunId,
        list: impl FnOnce(&'a RunDid) -> Part<'a, usize>,
        at: impl Fn(usize) -> Seq,
    ) -> Part<'a, usize> {
        let all = self.of_run(run, list);
        all.take(self.read_of(all, |&i| at(i)))
    }

    /// The halts of the run, in the order of the list.
    pub(crate) fn halts_of(&self, run: RunId) -> impl Iterator<Item = &'a Halted> + '_ {
        let r = self.records;
        let read = self.did_read(run, |d| d.halts.all(), |i| r.halted.at(i).at);
        read.iter().map(move |&i| {
            self.note();
            r.halted.at(i)
        })
    }

    /// The versions put in to the run, in the order of the list.
    pub(crate) fn put_in_of(&self, run: RunId) -> impl Iterator<Item = &'a PutIn> + '_ {
        let r = self.records;
        let read = self.did_read(run, |d| d.put_in.all(), |i| r.put_in.at(i).at);
        read.iter().map(move |&i| {
            self.note();
            r.put_in.at(i)
        })
    }

    /// The tellings of the run to hand in what it has, in the order of the list.
    pub(crate) fn hurried_of(&self, run: RunId) -> impl Iterator<Item = &'a Hurried> + '_ {
        let r = self.records;
        let read = self.did_read(run, |d| d.hurried.all(), |i| r.hurried.at(i).at);
        read.iter().map(move |&i| {
            self.note();
            r.hurried.at(i)
        })
    }

    /// The latest version of the block the run was told of: the one it started from, or one put in to it since.
    pub(crate) fn told(&self, run: &RunView<'a>, block: &BlockId) -> Option<Seq> {
        self.note();
        let put_in = self.of_run(run.started.run, |r| r.put_in.all());
        told_of(self.records, run.started, put_in, block, self.before)
    }

    /// The latest version of the block the run was told of before this place: the one it started from, or one put in
    /// to it before; none where the run did not start.
    pub(crate) fn told_before(&self, run: RunId, block: &BlockId, before: Seq) -> Option<Seq> {
        self.note();
        let started = self.records.started.at(self.run_at(run)?.start?);
        let put_in = self.of_run(run, |r| r.put_in.all());
        // default: records read as they stand bound the place by nothing more.
        let before = self.before.map_or(before, |read| read.min(before));
        told_of(self.records, started, put_in, block, Some(before))
    }

    /// The versions of the block that are read, of the index's versions of it, where it has any.
    fn versions_of(&self, block: &BlockId, at: &'a BlockAt) -> Versions<'a> {
        let list = at.versions.all();
        let list = list.take(self.read_of(list, |v| v.at));
        let empty = at.empty.all();
        let empty = empty.take(empty.partition_point(|k| *k < list.len()));
        let candidates = at.candidates.all();
        let candidates = candidates.take(candidates.partition_point(|k| *k < list.len()));
        let supposed = (self.supposed).and_then(|s| s.finish.writes.iter().position(|w| &w.block == block));
        Versions {
            n: at.n,
            list,
            empty,
            candidates,
            supposed,
        }
    }

    /// The versions of the block, where it has any.
    pub(crate) fn block(&self, block: &BlockId) -> Option<Versions<'a>> {
        self.note();
        let versions = match self.index.blocks.get(block) {
            Some(at) => self.versions_of(block, at),
            // A block only the finish supposed writes is numbered after every block of the index.
            None => {
                let j = self.supposed?.finish.writes.iter().position(|w| &w.block == block)?;
                Versions {
                    n: self.index.blocks.len() + j,
                    list: Part::none(),
                    empty: Part::none(),
                    candidates: Part::none(),
                    supposed: Some(j),
                }
            }
        };
        (versions.count() > 0).then_some(versions)
    }

    /// Every block that has a version, with its versions, in the order of the blocks' names. Read only with no finish
    /// supposed.
    pub(crate) fn blocks(&self) -> impl Iterator<Item = (&'a BlockId, Versions<'a>)> + '_ {
        debug_assert!(self.supposed.is_none(), "the blocks are read with no finish supposed");
        (self.index.blocks.iter())
            .map(|(block, at)| (block, self.versions_of(block, at)))
            .filter(|(_, versions)| versions.count() > 0)
            .inspect(|_| self.note())
    }

    /// The version of the block at this position among its versions.
    pub(crate) fn raw(&self, versions: Versions<'a>, k: usize) -> Raw<'a> {
        self.note();
        let Some(&version) = versions.list.get(k) else {
            let s = self
                .supposed
                .expect("a version after the index's is the finish supposed's");
            let w = &s.finish.writes[versions.supposed.expect("the finish supposed writes the block")];
            return Raw {
                at: s.finish.at,
                by: Some(s.finish.run),
                outsider: None,
                exchange: None,
                matters: !w.meaning_unchanged,
                value: w.value.as_deref(),
                empty: w.empty,
            };
        };
        raw_of(self.records, version.write)
    }

    /// The positions, in order, of the versions of the block between these two positions, both included, that can give
    /// the block a meaning of its own ([`BlockAt::candidates`]), the version the finish supposed writes among them where
    /// it can: each position given is one entry read, and the versions between them are not read.
    pub(crate) fn candidates_between(
        &self,
        versions: Versions<'a>,
        from: usize,
        to: usize,
    ) -> impl DoubleEndedIterator<Item = usize> + '_ {
        let list = versions.candidates;
        let start = list.partition_point(|&k| k < from);
        let end = list.partition_point(|&k| k <= to).max(start);
        // The version the finish supposed writes is after every one of the list, and is read against the last of them.
        let last = versions.list.len();
        let supposed = (versions.supposed.is_some() && (from..=to).contains(&last))
            .then(|| {
                let over = last.checked_sub(1).map(|j| self.raw(versions, j));
                may_give(&self.raw(versions, last), over.as_ref()).then_some(last)
            })
            .flatten();
        (list.skip(start).take(end - start).iter().copied())
            .chain(supposed)
            .inspect(|_| self.note())
    }

    /// The position among the block's versions (`versions`) of the latest one a run of the cell that finished wrote,
    /// written before the place `before` where one is given ([`CellAt::wrote`]): found by halving the positions the cell
    /// wrote, and the version the finish supposed writes where its run is of the cell.
    pub(crate) fn wrote_last(
        &self,
        cell: &CellId,
        block: &BlockId,
        versions: Versions<'a>,
        before: Option<Seq>,
    ) -> Option<usize> {
        self.note();
        let last = versions.list.len();
        let supposed = (self.supposed_of(cell))
            .filter(|s| versions.supposed.is_some() && before.is_none_or(|before| s.finish.at < before));
        if supposed.is_some() {
            return Some(last);
        }
        let wrote = self.cell(cell)?.wrote.get(block)?.all();
        let wrote = wrote.take(wrote.partition_point(|&k| k < last));
        let end = match before {
            Some(before) => wrote.partition_point(|&k| versions.list[k].at < before),
            None => wrote.len(),
        };
        end.checked_sub(1).and_then(|i| wrote.get(i)).copied()
    }

    /// The positions among the block's versions (`versions`) of those the run wrote, in order: the version its finish
    /// wrote of the block, named by its write, not only by its place, and, where the block's versions answer the
    /// questions of a cell's run, each version written from outside in one of `windows`, those of the questions the
    /// run's own agent asked ([`Indexed::asked_windows`]). Read of the records as they stand: the run's finish as the
    /// index keeps it, and, by halving, the block's versions at the finish's place and in each window, each version
    /// looked at counted.
    pub(crate) fn wrote_of(
        &self,
        block: &BlockId,
        versions: Versions<'a>,
        run: RunId,
        windows: Option<&[(Seq, Option<Seq>)]>,
    ) -> Vec<usize> {
        let r = self.records;
        let list = versions.list;
        let mut out = Vec::new();
        if let Some(i) = self.index.runs.runs.get(&run).and_then(|at| at.finish) {
            let finish = r.finished.at(i);
            let mut k = list.partition_point(|v| v.at < finish.at);
            while let Some(v) = list.get(k).filter(|v| v.at == finish.at) {
                self.note();
                if matches!(v.write, WriteAt::Run(f, j) if f == i && finish.writes[j].block == *block) {
                    out.push(k);
                }
                k += 1;
            }
        }
        if let Some(windows) = windows {
            for &(asked, next) in windows {
                let from = list.partition_point(|v| v.at <= asked);
                // default: the window of a question no question or answer followed reaches to the block's last version.
                let to = next.map_or(list.len(), |next| list.partition_point(|v| v.at <= next));
                for k in from..to {
                    self.note();
                    let outside = (list.get(k)).is_some_and(
                        |v| matches!(v.write, WriteAt::Written(w) if r.written.at(w).by == Outsider::Outside),
                    );
                    if outside {
                        out.push(k);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The positions among the block's versions (`versions`) of the latest `count` that hold something and are numbered
    /// below `below`, a version's number being its position counted from one, or of the latest of all where none is
    /// given, in order; and how many that hold something come before them. The versions that hold nothing are counted
    /// by halving the list of their positions, and the page is found by walking back from the number asked, past those
    /// that hold nothing, each position walked counted.
    pub(crate) fn page_of(&self, versions: Versions<'a>, below: Option<u64>, count: usize) -> (Vec<usize>, usize) {
        let all = versions.list.len();
        // default: a number past what a position can count asks for the latest, as no number does.
        let asked = below.and_then(|below| usize::try_from(below.saturating_sub(1)).ok());
        // default: a page asked for below no number, or one past the versions, is the latest.
        let end = asked.map_or(all, |end| end.min(all));
        let empty = versions.empty;
        let mut skipped = empty.partition_point(|k| *k < end);
        self.note();
        let holding = end - skipped;
        let mut page = Vec::with_capacity(count.min(holding));
        let mut k = end;
        while page.len() < count && k > 0 {
            k -= 1;
            self.note();
            if skipped > 0 && empty.get(skipped - 1) == Some(&k) {
                // A run of versions that hold nothing ends here: it is passed at once. Along the positions of those that
                // hold nothing, a position less its place in the list is the same all through a run, so the run's first
                // is found by doubling the step back from its last while that holds, then halving: as many looks as the
                // run's length takes, whatever the list's.
                let run = k - (skipped - 1);
                let in_run = |i: usize| empty.get(i).is_some_and(|at| at - i == run);
                let (mut low, mut high) = (0, skipped - 1);
                let mut step = 1;
                while step <= high {
                    self.note();
                    if in_run(high - step) {
                        high -= step;
                        step *= 2;
                    } else {
                        low = high - step + 1;
                        break;
                    }
                }
                while low < high {
                    let middle = low + (high - low) / 2;
                    self.note();
                    if in_run(middle) {
                        high = middle;
                    } else {
                        low = middle + 1;
                    }
                }
                skipped = low;
                k = run + low;
                continue;
            }
            page.push(k);
        }
        page.reverse();
        let earlier = holding - page.len();
        (page, earlier)
    }

    /// The place of the latest of the block's versions (`versions`) written at or before the place `through` that holds
    /// something, as its write recorded it: found by halving, a run of versions that hold nothing passed as a page of
    /// them passes it ([`Indexed::page_of`]).
    pub(crate) fn latest_holding(&self, versions: Versions<'a>, through: Seq) -> Option<Seq> {
        let end = versions.list.partition_point(|v| v.at <= through);
        self.note();
        let (page, _) = self.page_of(versions, Some(end as u64 + 1), 1);
        page.first().and_then(|&k| versions.list.get(k)).map(|v| v.at)
    }

    /// The position among the block's versions (`versions`) of the version the write at this position of the list of
    /// writes wrote: named by the write, not only by its place, where a run's finish shares it. Found by halving.
    pub(crate) fn written_at(&self, versions: Versions<'a>, i: usize) -> Option<usize> {
        let at = self.records.written.get(i)?.at;
        let list = versions.list;
        let mut k = list.partition_point(|v| v.at < at);
        while let Some(v) = list.get(k).filter(|v| v.at == at) {
            self.note();
            if v.write == WriteAt::Written(i) {
                return Some(k);
            }
            k += 1;
        }
        None
    }

    /// The window of each question the run's own agent asked, not the engine as the run, in the order of the list: from
    /// the question's place to the next place a question or an answer of the work was written at, or to no end where
    /// none was. A version of a block of answers written from outside in one is the run's, as the latest question and
    /// answer before it say ([`Records::asked_and_answered_before`]). The run's questions are those the index keeps of
    /// it; the next question and answer are found by halving where the questions and the answers are each in order,
    /// else by reading them whole, each read counted.
    pub(crate) fn asked_windows(&self, run: RunId) -> Vec<(Seq, Option<Seq>)> {
        let r = self.records;
        let asked = self.of_run(run, |did| did.questions.all());
        let in_order = self.index.asked_in_order();
        let mut out = Vec::new();
        for &i in asked.iter() {
            self.note();
            let q = r.questions.at(i);
            if q.engine {
                continue;
            }
            let next = if in_order {
                self.noted(2);
                let question = r.questions.tail_from(i + 1).first().map(|next| next.at);
                let answer = (r.answers.tail_from(r.answers.partition_point(|a| a.at <= q.at)).first()).map(|a| a.at);
                [question, answer].into_iter().flatten().min()
            } else {
                self.noted(r.questions.len() + r.answers.len());
                let questions = r.questions.tail_from(0).iter().map(|q| q.at);
                let answers = r.answers.tail_from(0).iter().map(|a| a.at);
                questions.chain(answers).filter(|at| *at > q.at).min()
            };
            out.push((q.at, next));
        }
        out
    }

    /// The position of the block's first version at or after the place: how many of its versions are before it, found
    /// by halving them.
    pub(crate) fn first_from(&self, versions: Versions<'a>, at: Seq) -> usize {
        self.note();
        versions.list.partition_point(|v| v.at < at)
    }

    /// The first position below `below` of a version of the block written at this place.
    pub(crate) fn first_at(&self, versions: Versions<'a>, at: Seq, below: usize) -> Option<usize> {
        self.note();
        let list = versions.list.take(below);
        let i = list.partition_point(|v| v.at < at);
        if list.get(i).is_some_and(|v| v.at == at) {
            return Some(i);
        }
        let supposed = (self.supposed).filter(|s| versions.supposed.is_some() && s.finish.at == at);
        let k = versions.list.len();
        (supposed.is_some() && k < below).then_some(k)
    }

    /// The place of the latest version of the block a person wrote.
    pub(crate) fn person(&self, block: &BlockId) -> Option<Seq> {
        self.note();
        let people = self.index.blocks.get(block)?.people.all();
        people.take(self.read_of(people, |at| *at)).last().copied()
    }

    /// The pauses and lettings on that are read, by their positions, in the order of their places.
    fn pauses_read(&self) -> Part<'a, usize> {
        let all = self.index.pauses.all();
        all.take(self.read_of(all, |&i| self.records.pauses.at(i).at))
    }

    /// Where the stretch of pauses that holds the work began, of those read: the earliest of the pauses that hold
    /// ([`Pause::counts`]) read since the latest letting on read, the list read back from the latest
    /// ([`Records::paused_since`]). None where no such pause is read since the latest letting on read.
    pub(crate) fn paused_since(&self) -> Option<Seq> {
        (self.pauses_back().take_while(|p| p.paused))
            .filter(|p| p.counts())
            .last()
            .map(|p| p.at)
    }

    /// The pauses and lettings on, from the latest place back.
    pub(crate) fn pauses_back(&self) -> impl Iterator<Item = &'a Pause> + '_ {
        self.pauses_read().iter().rev().map(|&i| {
            self.note();
            self.records.pauses.at(i)
        })
    }
}

/// Whether the records can be those of a work: the first fault found, each kind looked for in turn and each found in
/// one pass, with the index for what one entry says of others.
pub(crate) fn check(records: &Records, index: &Index) -> Result<(), RecordFault> {
    let mut runs = BTreeSet::new();
    for s in records.started.tail_from(0) {
        if !runs.insert(s.run) {
            return Err(RecordFault::RunTwice(s.run));
        }
    }
    // Each list that names a run, in turn, with no iterator chained over them, as an unoptimised build pays for each
    // step of a chain at every list after it.
    macro_rules! each_named {
        ($($list:ident),*) => {
            $(
                for entry in records.$list.tail_from(0) {
                    if !runs.contains(&entry.run) {
                        return Err(RecordFault::UnknownRun(entry.run));
                    }
                }
            )*
        };
    }
    each_named!(
        rounds, returned, halted, finished, abandoned, put_in, hurried, questions
    );
    let mut finished = BTreeSet::new();
    for f in records.finished.tail_from(0) {
        if !finished.insert(f.run) {
            return Err(RecordFault::FinishedTwice(f.run));
        }
        let mut blocks = BTreeSet::new();
        if !f.writes.iter().all(|w| blocks.insert(&w.block)) {
            return Err(RecordFault::WroteTwice(f.run));
        }
    }
    if let Some(a) = records
        .abandoned
        .tail_from(0)
        .iter()
        .find(|a| finished.contains(&a.run))
    {
        return Err(RecordFault::FinishedAndAbandoned(a.run));
    }
    for run in &runs {
        let at = &index.runs.runs[run];
        if at.returns.len() > at.rounds.len() {
            return Err(RecordFault::ReturnedWithoutRound(*run));
        }
    }
    let halted = |halt: &HaltId| index.halts.get(halt).is_some_and(|h| h.made.is_some());
    let mut done = BTreeSet::new();
    for d in records.done.tail_from(0) {
        if !halted(&d.halt) {
            return Err(RecordFault::UnknownHalt(d.halt));
        }
        if !done.insert(d.halt) {
            return Err(RecordFault::DoneTwice(d.halt));
        }
    }
    for h in records.held.tail_from(0) {
        for halt in [h.halt, h.wait] {
            if !halted(&halt) {
                return Err(RecordFault::UnknownHalt(halt));
            }
        }
    }
    // Whether a place is taken twice, by every place sorted once; where one is, the places are read again in their
    // order to name the first met twice, as a set of those seen finds it, which the sort would not.
    let mut places = kept::every_place(records);
    places.sort_unstable();
    if places.windows(2).any(|pair| pair[0] == pair[1]) {
        let mut seen = BTreeSet::new();
        for at in records.entry_places() {
            if !seen.insert(at) {
                return Err(RecordFault::PlaceTwice(at));
            }
        }
    }
    for p in records.put_in.tail_from(0) {
        put_in_fault(records, index, p)?;
    }
    for a in records.answers.tail_from(0) {
        let asked = (index.questions.get(a.question.as_str()))
            .into_iter()
            .flat_map(|q| q.versions.iter())
            .map(|&i| records.questions.at(i))
            .any(|q| q.at == a.version && !q.withdrawn && q.at < a.at);
        if !asked {
            return Err(RecordFault::AnswerNoVersion(a.at));
        }
    }
    // A reopen and the cancel before it come in turn: each reopen has a cancel after the reopen before it.
    let mut reopens = records.reopens.tail_from(0).to_vec();
    reopens.sort();
    let mut cancels = records.cancels.tail_from(0).to_vec();
    cancels.sort();
    for reopen in records.reopens.tail_from(0) {
        let before = reopens[..reopens.partition_point(|at| at < reopen)].last();
        let cancel = cancels[..cancels.partition_point(|at| at < reopen)].last();
        let cancelled = cancel.is_some_and(|cancel| before.is_none_or(|before| cancel > before));
        if !cancelled {
            return Err(RecordFault::ReopenedNotCancelled(*reopen));
        }
    }
    for c in records.halted.tail_from(0) {
        // The engine's wait for a call held is made as the call is held, which is after the run that asked for it has
        // finished.
        let waits = index.halts.get(&c.halt).is_some_and(|h| !h.held_until.is_empty());
        let run = &index.runs.runs[&c.run];
        let finish = run.finish.map(|i| records.finished.at(i).at);
        let ended = finish.into_iter().chain(run.abandoned).any(|at| at < c.at);
        if ended && !waits {
            return Err(RecordFault::HaltedAfterEnd(c.halt));
        }
    }
    for f in records.finished.tail_from(0) {
        let Some(dealt_with) = &f.dealt_with else {
            continue;
        };
        let run = &index.runs.runs[&f.run];
        let basis = run.start.map(|i| &records.started.at(i).basis);
        // default: a run no version put in names was given none.
        let put_in = index.did.get(&f.run).map_or(Part::none(), |d| d.put_in.all());
        let mut named = BTreeSet::new();
        for block in dealt_with {
            if !named.insert(block) {
                return Err(RecordFault::DealtWithTwice(f.run));
            }
            let began_with = basis.is_some_and(|b| b.contains_key(block));
            let put_in = (put_in.iter()).any(|&i| &records.put_in.at(i).block == block);
            if !began_with && !put_in {
                return Err(RecordFault::DealtWithUnknown(f.run));
            }
        }
    }
    for run in &runs {
        order_fault(records, &index.runs.runs[run], *run)?;
    }
    Ok(())
}

/// What is wrong with the order of a run's own entries: its basis is read before it starts, its rounds, returns, finish
/// and abandonment come after it starts, and each return after the round it ends.
fn order_fault(records: &Records, at: &RunAt, run: RunId) -> Result<(), RecordFault> {
    let Some(start) = at.start.map(|i| records.started.at(i)) else {
        return Ok(());
    };
    if start.basis.values().flatten().any(|version| *version >= start.at) {
        return Err(RecordFault::BasisAfterStart(run));
    }
    let mut began: Vec<Seq> = at.rounds.iter().copied().collect();
    let mut ended: Vec<Seq> = at.returns.iter().map(|&i| records.returned.at(i).at).collect();
    began.sort_unstable();
    ended.sort_unstable();
    let finish = at.finish.map(|i| records.finished.at(i).at);
    let before_start = (began.iter().copied().chain(finish).chain(at.abandoned)).any(|at| at < start.at);
    if before_start {
        return Err(RecordFault::BeforeStart(run));
    }
    if began.iter().zip(&ended).any(|(began, ended)| ended < began) {
        return Err(RecordFault::ReturnedBeforeRound(run));
    }
    Ok(())
}

/// What is wrong with a version put into a round: it is no version of its block, it was written at the place it was
/// put in or after, or its run had no round under way there, between a round's beginning and its end, and before the
/// run finished. A run abandoned has its round under way until that round ends, and what was given it meanwhile, as
/// the owner's words its hook gave it, is put in all the same: its session holds them.
fn put_in_fault(records: &Records, index: &Index, p: &PutIn) -> Result<(), RecordFault> {
    let wrote = (index.blocks.get(&p.block)).is_some_and(|b| {
        let i = b.versions.partition_point(|v| v.at < p.version);
        b.versions.get(i).is_some_and(|v| v.at == p.version)
    });
    if !wrote {
        return Err(RecordFault::PutInNoVersion(p.at));
    }
    if p.version >= p.at {
        return Err(RecordFault::PutInBeforeWritten(p.at));
    }
    let run = &index.runs.runs[&p.run];
    let mut began: Vec<Seq> = run.rounds.iter().copied().collect();
    let mut ended: Vec<Seq> = run.returns.iter().map(|&i| records.returned.at(i).at).collect();
    began.sort();
    ended.sort();
    let in_round = (began.iter().enumerate()).any(|(i, b)| *b < p.at && ended.get(i).is_none_or(|e| *e > p.at));
    let gone = run.finish.is_some_and(|i| records.finished.at(i).at <= p.at);
    if !in_round || gone {
        return Err(RecordFault::PutInNoRound(p.at));
    }
    Ok(())
}
