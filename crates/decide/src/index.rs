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
//! last worked from are found without going through the versions of the block one by one.
//!
//! The index's first part, [`Runs`], says where the runs are and what became of each, from five lists alone. A question
//! about the runs and nothing else (whether a round is under way, whether the work began or ended, a cell's latest
//! finish) builds that part alone and reads it through [`RunsRead`], the part of [`Indexed`] that reads the runs: the
//! engine asks some of them for every work at every event, and building the whole index for them would read every list.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Deref;

use crate::flow::{BlockId, CellId};
use crate::meaning::{gives_meaning, says_nothing};
use crate::questions;
use crate::records::{
    self, Cause, Finished, HaltId, Halted, Hurried, Outsider, Pause, PutIn, Questioned, RecordFault, Records, Returned,
    RunId, Seq, Started,
};

/// Where the entries of one work's records are.
#[derive(Debug, Default)]
pub(crate) struct Index {
    /// Where the runs are, and what became of each.
    runs: Runs,
    /// What each run any of the halts, the versions put in and the tellings names was given or asked, by its name.
    did: BTreeMap<RunId, RunDid>,
    /// Every cell a start, a letting go or a question names.
    cells: BTreeMap<CellId, CellAt>,
    /// Every block that has a version.
    blocks: BTreeMap<BlockId, BlockAt>,
    /// Every halt the halts, results and holdings name.
    halts: BTreeMap<HaltId, HaltAt>,
    /// Every question, by its name.
    questions: BTreeMap<String, questions::Entries>,
    /// The pauses and lettings on, by their positions, in the order of their places.
    pauses: Vec<usize>,
}

/// Where a work's runs are, and what became of each: their starts, rounds, returns, finishes and abandonings. It is the
/// part of the index that says whether a run is open or under way, whether a cell has finished and where a work stands
/// as a whole, and it is built alone ([`Runs::of`]) where nothing else is asked, so that a question about the runs
/// reads only the five lists that answer it.
#[derive(Debug, Default)]
pub(crate) struct Runs {
    /// Every run any of the five lists names, by its name.
    runs: BTreeMap<RunId, RunAt>,
    /// The runs that started and neither finished nor were abandoned, in the order of their names.
    open: Vec<RunId>,
    /// The runs more of whose rounds began than ended, started or not, in the order of their names.
    unended: Vec<RunId>,
    /// Every cell a start names, with its runs.
    cells: BTreeMap<CellId, CellRuns>,
}

/// Where the entries of one run that say what became of it are.
#[derive(Debug, Default)]
struct RunAt {
    /// Its start: the last of the list that names it, which stands for the run.
    start: Option<usize>,
    /// Its finish: the first of the list that names it.
    finish: Option<usize>,
    /// The earliest place it was abandoned at.
    abandoned: Option<Seq>,
    /// The places its rounds began at, in the order of the list.
    rounds: Vec<Seq>,
    /// Its returns, in the order of the list.
    returns: Vec<usize>,
}

/// Where the entries of what one run asked and was given are.
#[derive(Debug, Default)]
struct RunDid {
    /// Its halts, in the order of the list.
    halts: Vec<usize>,
    /// The versions put in to it, in the order of the list.
    put_in: Vec<usize>,
    /// The tellings to hand in what it has, in the order of the list.
    hurried: Vec<usize>,
}

/// The runs of one cell.
#[derive(Debug, Default)]
struct CellRuns {
    /// Its runs, by the start that stands for each, in the order of those starts' places.
    runs: Vec<(Seq, RunId)>,
    /// Its runs that finished, in the order of their finishes' places.
    finished: Vec<FinishAt>,
    /// Whether a run that finished has a start of this cell, whichever of its starts stands for it.
    ended_here: bool,
}

/// What the index keeps of one cell beside its runs.
#[derive(Debug, Default)]
struct CellAt {
    /// The places the owner let it go on at, in order.
    let_go: Vec<Seq>,
    /// The latest start of a run of it that finished and had a reason that goes forward.
    forward: Option<Seq>,
    /// Of each block, the latest version a run of it that finished dealing with the block was told of.
    consumed: Vec<(BlockId, Seq)>,
    /// Of each block, the latest version a run of it that finished and was not abandoned was told of.
    seen: Vec<(BlockId, Seq)>,
    /// The halts its runs asked for as their returns were taken that no run of it that finished was given, by their
    /// positions, in the order of their places.
    owed: Vec<usize>,
    /// The latest versions of the questions that are its and hold the work at it, by their positions, in the order of
    /// the questions' names.
    held: Vec<usize>,
    /// Of each block, the positions among its versions, in order, of those a run of it that finished wrote.
    wrote: Vec<(BlockId, Vec<usize>)>,
}

/// A run of a cell that finished.
#[derive(Clone, Copy, Debug)]
struct FinishAt {
    run: RunId,
    /// The position of its finish.
    finish: usize,
    /// The latest start of this run and of every run of the cell that finished before it.
    highest: Seq,
}

/// The versions of one block.
#[derive(Debug, Default)]
struct BlockAt {
    /// Its number among the index's blocks.
    n: usize,
    /// Its versions, in the order of their places; at one place, a person's or the outside's before a run's.
    versions: Vec<VersionAt>,
    /// The place of the latest version a person wrote.
    person: Option<Seq>,
    /// The positions among its versions, in order, of those that give the block a meaning of its own under some flow
    /// ([`candidates_of`]); a version at none of them changes nothing in the block's meaning under any flow.
    candidates: Vec<usize>,
}

#[derive(Clone, Copy, Debug)]
struct VersionAt {
    at: Seq,
    write: WriteAt,
}

/// Which entry wrote a version.
#[derive(Clone, Copy, Debug)]
enum WriteAt {
    /// A person's or the outside's write, by its position.
    Written(usize),
    /// A run's finish, by its position, and the write's among the finish's writes.
    Run(usize, usize),
}

/// What the index keeps of one halt.
#[derive(Debug, Default)]
struct HaltAt {
    /// Whether a halt of this name was made.
    halted: bool,
    /// Whether it has a result.
    done: bool,
    /// Whether a holding of a call made it the engine's wait.
    waited: bool,
}

impl Runs {
    /// Where the runs of these records are: one pass over each of the starts, rounds, returns, finishes and
    /// abandonings, and one over the runs they name.
    pub(crate) fn of(records: &Records) -> Runs {
        let mut runs: BTreeMap<RunId, RunAt> = BTreeMap::new();
        for (i, s) in records.started.iter().enumerate() {
            runs.entry(s.run).or_default().start = Some(i);
        }
        for r in &records.rounds {
            runs.entry(r.run).or_default().rounds.push(r.at);
        }
        for (i, r) in records.returned.iter().enumerate() {
            runs.entry(r.run).or_default().returns.push(i);
        }
        for (i, f) in records.finished.iter().enumerate() {
            runs.entry(f.run).or_default().finish.get_or_insert(i);
        }
        for a in &records.abandoned {
            let earliest = runs.entry(a.run).or_default().abandoned.get_or_insert(a.at);
            *earliest = (*earliest).min(a.at);
        }
        let mut cells: BTreeMap<CellId, CellRuns> = BTreeMap::new();
        for s in &records.started {
            if runs.get(&s.run).is_some_and(|run| run.finish.is_some()) {
                cell_mut(&mut cells, &s.cell).ended_here = true;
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
            let s = &records.started[start];
            let cell = cell_mut(&mut cells, &s.cell);
            cell.runs.push((s.at, id));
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
        for cell in cells.values_mut() {
            cell.runs.sort_by_key(|(at, _)| *at);
            cell.finished.sort_by_key(|f| records.finished[f.finish].at);
            let mut highest: Option<Seq> = None;
            for f in &mut cell.finished {
                if let Some(before) = highest {
                    f.highest = f.highest.max(before);
                }
                highest = Some(f.highest);
            }
        }
        Runs {
            runs,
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
        let mut index = Index {
            runs: Runs::of(records),
            ..Index::default()
        };
        let did = &mut index.did;
        for (i, c) in records.halted.iter().enumerate() {
            did.entry(c.run).or_default().halts.push(i);
            index.halts.entry(c.halt).or_default().halted = true;
        }
        for d in &records.done {
            index.halts.entry(d.halt).or_default().done = true;
        }
        for h in &records.held {
            index.halts.entry(h.wait).or_default().waited = true;
        }
        for (i, p) in records.put_in.iter().enumerate() {
            did.entry(p.run).or_default().put_in.push(i);
        }
        for (i, h) in records.hurried.iter().enumerate() {
            did.entry(h.run).or_default().hurried.push(i);
        }
        // A person's and the outside's writes go in first, then the runs', so that the sort keeps them first at one
        // place, as the walk has always read them.
        for (i, w) in records.written.iter().enumerate() {
            let block = block_mut(&mut index.blocks, &w.block);
            block.versions.push(VersionAt {
                at: w.at,
                write: WriteAt::Written(i),
            });
            if w.by == Outsider::Person {
                block.person = block.person.max(Some(w.at));
            }
        }
        for (i, f) in records.finished.iter().enumerate() {
            for (j, w) in f.writes.iter().enumerate() {
                block_mut(&mut index.blocks, &w.block).versions.push(VersionAt {
                    at: f.at,
                    write: WriteAt::Run(i, j),
                });
            }
        }
        for (n, block) in index.blocks.values_mut().enumerate() {
            block.n = n;
            block.versions.sort_by_key(|v| v.at);
            block.candidates = candidates_of(records, &block.versions);
        }
        // Of each cell, where in each block's versions its runs that finished wrote, in the order of the positions.
        for (block, at) in &index.blocks {
            for (k, version) in at.versions.iter().enumerate() {
                let WriteAt::Run(i, _) = version.write else {
                    continue;
                };
                let writer = index.runs.runs.get(&records.finished[i].run).and_then(|run| run.start);
                // default: a run no start names has no cell, so what it wrote is no cell's.
                let Some(start) = writer else {
                    continue;
                };
                let cell = cell_mut(&mut index.cells, &records.started[start].cell);
                match cell.wrote.iter_mut().find(|(b, _)| b == block) {
                    Some((_, list)) => list.push(k),
                    None => cell.wrote.push((block.clone(), vec![k])),
                }
            }
        }
        // What each cell keeps of what its runs did, read run by run in the order of their names.
        let mut given: BTreeMap<&CellId, BTreeSet<HaltId>> = BTreeMap::new();
        let mut asked: BTreeMap<&CellId, Vec<usize>> = BTreeMap::new();
        let no_did = RunDid::default();
        for (&id, run) in &index.runs.runs {
            let Some(start) = run.start else {
                continue;
            };
            let s = &records.started[start];
            let cell = cell_mut(&mut index.cells, &s.cell);
            let Some(finish) = run.finish else {
                continue;
            };
            let f = &records.finished[finish];
            // default: a run that no halt, version put in or telling names asked for and was given none.
            let did = index.did.get(&id).unwrap_or(&no_did);
            if s.because.iter().any(Cause::forward) {
                cell.forward = cell.forward.max(Some(s.at));
            }
            let told = |block: &BlockId| told_of(records, s, &did.put_in, block, None);
            let dealt: Vec<&BlockId> = match &f.dealt_with {
                Some(named) => named.iter().collect(),
                None => s.basis.keys().collect(),
            };
            for block in dealt {
                if let Some(version) = told(block) {
                    raise(&mut cell.consumed, block, version);
                }
            }
            if run.abandoned.is_none() {
                let put_in = did.put_in.iter().map(|&i| &records.put_in[i].block);
                for block in s.basis.keys().chain(put_in) {
                    if let Some(version) = told(block) {
                        raise(&mut cell.seen, block, version);
                    }
                }
            }
            for cause in &s.because {
                if let Cause::Results { halts } = cause {
                    given.entry(&s.cell).or_default().extend(halts.iter().copied());
                }
            }
            let ended = run.returns.iter().map(|&i| records.returned[i].at).max();
            for &i in &did.halts {
                let c = &records.halted[i];
                if ended.is_none_or(|e| c.at > e) && c.at < f.at {
                    asked.entry(&s.cell).or_default().push(i);
                }
            }
        }
        for (id, cell) in index.cells.iter_mut() {
            if let Some(asked) = asked.remove(id) {
                let given = given.get(id);
                let mut owed: Vec<usize> = (asked.into_iter())
                    .filter(|&i| given.is_none_or(|g| !g.contains(&records.halted[i].halt)))
                    .collect();
                owed.sort_by_key(|&i| records.halted[i].at);
                cell.owed = owed;
            }
        }
        for l in &records.let_go {
            cell_mut(&mut index.cells, &l.cell).let_go.push(l.at);
        }
        for cell in index.cells.values_mut() {
            cell.let_go.sort();
        }
        for (name, question) in questions::entries(records) {
            let standing = question.standing(records);
            if standing.holds() {
                cell_mut(&mut index.cells, &standing.latest.cell)
                    .held
                    .push(question.latest);
            }
            index.questions.insert(name.to_owned(), question);
        }
        index.pauses = (0..records.pauses.len()).collect();
        index.pauses.sort_by_key(|&i| records.pauses[i].at);
        index
    }
}

/// The block's entry, made where it has none. Its name is copied only then: the map's entry would take a copy of it for
/// every version.
fn block_mut<'i>(blocks: &'i mut BTreeMap<BlockId, BlockAt>, block: &BlockId) -> &'i mut BlockAt {
    let known = blocks.contains_key(block);
    if !known {
        blocks.insert(block.clone(), BlockAt::default());
    }
    blocks.get_mut(block).expect("made above")
}

/// The cell's entry, made where it has none. Its name is copied only then: the map's entry would take a copy of it for
/// every run.
fn cell_mut<'i, T: Default>(cells: &'i mut BTreeMap<CellId, T>, cell: &CellId) -> &'i mut T {
    let known = cells.contains_key(cell);
    if !known {
        cells.insert(cell.clone(), T::default());
    }
    cells.get_mut(cell).expect("made above")
}

/// The version a write recorded, before the walk reads its meaning.
fn raw_of(records: &Records, write: WriteAt) -> Raw<'_> {
    match write {
        WriteAt::Written(i) => {
            let w = &records.written[i];
            Raw {
                at: w.at,
                by: None,
                outsider: Some(w.by),
                matters: w.matters || w.by == Outsider::Person,
                value: w.value.as_deref(),
                empty: w.empty,
            }
        }
        WriteAt::Run(i, j) => {
            let f = &records.finished[i];
            let w = &f.writes[j];
            Raw {
                at: f.at,
                by: Some(f.run),
                outsider: None,
                matters: !w.meaning_unchanged,
                value: w.value.as_deref(),
                empty: w.empty,
            }
        }
    }
}

/// The positions among the sorted versions of a block of those that give it a meaning of its own under some flow: each
/// where the reading of meaning ([`gives_meaning`]) says so with its most generous reading of what depends on the flow
/// and on the round that wrote it, that the round saw the meaning only where no run wrote it, and that no entries are
/// added to the block, so that an empty text says nothing only where nothing or an empty one stands before it.
fn candidates_of(records: &Records, versions: &[VersionAt]) -> Vec<usize> {
    let mut candidates = Vec::new();
    let mut over: Option<Raw<'_>> = None;
    for (k, version) in versions.iter().enumerate() {
        let v = raw_of(records, version.write);
        let nothing = says_nothing(v.empty, over.map(|o| o.empty), false);
        let gives = gives_meaning(v.value, over.map(|o| o.value), v.matters, v.by.is_none(), nothing);
        if gives {
            candidates.push(k);
        }
        over = Some(v);
    }
    candidates
}

/// Raises the block's version in the list to this one, where it is later or the block has none.
fn raise(versions: &mut Vec<(BlockId, Seq)>, block: &BlockId, version: Seq) {
    match versions.iter_mut().find(|(b, _)| b == block) {
        Some((_, v)) => *v = (*v).max(version),
        None => versions.push((block.clone(), version)),
    }
}

/// What the run was told of the block ([`Records::told`]), read from the versions put in to it by their positions, the
/// only ones the index gives it.
fn told_of(
    records: &Records,
    started: &Started,
    put_in: &[usize],
    block: &BlockId,
    before: Option<Seq>,
) -> Option<Seq> {
    records::told_of(started, put_in.iter().map(|&i| &records.put_in[i]), block, before)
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
    list: &'a [VersionAt],
    /// The positions of those that can give the block a meaning ([`candidates_of`]).
    candidates: &'a [usize],
}

impl Versions<'_> {
    /// How many versions the block has.
    pub(crate) fn count(&self) -> usize {
        self.list.len()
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
    /// Whether its writer said it changes the block's meaning: a person's write always does.
    pub(crate) matters: bool,
    pub(crate) value: Option<&'a str>,
    pub(crate) empty: bool,
}

/// The records with where their runs are: what a question about the runs alone reads them through, and the part of
/// [`Indexed`] that reads the runs.
pub(crate) struct RunsRead<'a> {
    records: &'a Records,
    runs: &'a Runs,
    /// How many entries it has given.
    read: Cell<u64>,
}

impl<'a> RunsRead<'a> {
    /// These records with where their runs are, worked out from them.
    pub(crate) fn new(records: &'a Records, runs: &'a Runs) -> Self {
        Self {
            records,
            runs,
            read: Cell::new(0),
        }
    }

    /// The records, for what is read of the lists kept whole: the cancels, the merges and the like.
    pub(crate) fn records(&self) -> &'a Records {
        self.records
    }

    /// How many entries it has given.
    pub(crate) fn read(&self) -> u64 {
        self.read.get()
    }

    fn note(&self) {
        self.read.set(self.read.get() + 1);
    }

    /// The run of this name that started.
    pub(crate) fn run(&self, id: RunId) -> Option<RunView<'a>> {
        let at = self.runs.runs.get(&id)?;
        let start = at.start?;
        self.note();
        Some(RunView {
            started: &self.records.started[start],
            finished: at.finish.map(|i| &self.records.finished[i]),
            abandoned: at.abandoned.is_some(),
            began: at.rounds.len(),
            ended: at.returns.len(),
        })
    }

    /// Every run that started, in the order of their names.
    pub(crate) fn runs(&self) -> impl Iterator<Item = RunView<'a>> + '_ {
        self.runs.runs.keys().filter_map(|&id| self.run(id))
    }

    /// The runs that started and neither finished nor were abandoned, in the order of their names.
    pub(crate) fn open(&self) -> impl Iterator<Item = RunView<'a>> + '_ {
        self.runs.open.iter().filter_map(|&id| self.run(id))
    }

    /// The runs that started and more of whose rounds began than ended, in the order of their names.
    pub(crate) fn unended(&self) -> impl Iterator<Item = RunView<'a>> + '_ {
        self.runs.unended.iter().filter_map(|&id| self.run(id))
    }

    /// Whether some run, started or not, has more rounds begun than ended.
    pub(crate) fn any_unended(&self) -> bool {
        self.note();
        !self.runs.unended.is_empty()
    }

    /// One of the lists kept of the cell's runs.
    fn of_cell_runs<T>(&self, cell: &CellId, list: impl FnOnce(&'a CellRuns) -> &'a [T]) -> &'a [T] {
        // default: a cell no start names has no runs and no finishes.
        self.runs.cells.get(cell).map_or(&[] as &[T], list)
    }

    /// The runs of the cell, in the order of their starts.
    pub(crate) fn runs_of(&self, cell: &CellId) -> impl DoubleEndedIterator<Item = RunView<'a>> + '_ {
        let runs: &'a [(Seq, RunId)] = self.of_cell_runs(cell, |c| c.runs.as_slice());
        runs.iter().filter_map(|&(_, id)| self.run(id))
    }

    /// The runs of the cell that finished, in the order of their finishes.
    pub(crate) fn finished_of(&self, cell: &CellId) -> impl DoubleEndedIterator<Item = Fin<'a>> + '_ {
        let finished: &'a [FinishAt] = self.of_cell_runs(cell, |c| c.finished.as_slice());
        finished.iter().filter_map(|f| {
            Some(Fin {
                run: self.run(f.run)?,
                finish: &self.records.finished[f.finish],
                highest: f.highest,
            })
        })
    }

    /// Whether a run of the cell finished.
    pub(crate) fn has_finished(&self, cell: &CellId) -> bool {
        self.note();
        self.runs.cells.get(cell).is_some_and(|c| !c.finished.is_empty())
    }

    /// Whether a run that finished has a start of the cell, whichever of its starts stands for it.
    pub(crate) fn ended_here(&self, cell: &CellId) -> bool {
        self.note();
        self.runs.cells.get(cell).is_some_and(|c| c.ended_here)
    }

    fn run_at(&self, run: RunId) -> Option<&'a RunAt> {
        self.runs.runs.get(&run)
    }

    /// The place the run's latest round began at.
    pub(crate) fn last_round(&self, run: RunId) -> Option<Seq> {
        self.note();
        self.run_at(run)?.rounds.iter().max().copied()
    }

    /// The run's return at the latest place, the last of the list where two share it.
    pub(crate) fn last_return(&self, run: RunId) -> Option<&'a Returned> {
        self.note();
        let returns = &self.run_at(run)?.returns;
        returns.iter().map(|&i| &self.records.returned[i]).max_by_key(|r| r.at)
    }
}

/// The records with their index: what the walk reads them through. It reads the runs as [`RunsRead`] does, through the
/// one it holds, which counts every entry either gives.
pub(crate) struct Indexed<'a> {
    runs: RunsRead<'a>,
    index: &'a Index,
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
            runs: RunsRead::new(records, &index.runs),
            index,
        }
    }

    fn cell(&self, cell: &CellId) -> Option<&'a CellAt> {
        self.index.cells.get(cell)
    }

    /// One of the lists the index keeps of the cell beside its runs.
    fn of_cell<T>(&self, cell: &CellId, list: impl FnOnce(&'a CellAt) -> &'a [T]) -> &'a [T] {
        // default: a cell no start, letting go or question names has no lettings go, calls owed or questions held.
        self.cell(cell).map_or(&[] as &[T], list)
    }

    /// Every cell the records name, in the order of their names.
    pub(crate) fn cells(&self) -> impl Iterator<Item = &'a CellId> + '_ {
        self.index.cells.keys().inspect(|_| self.note())
    }

    /// The place the owner last let the cell go on at.
    pub(crate) fn let_go(&self, cell: &CellId) -> Option<Seq> {
        self.note();
        self.cell(cell).and_then(|c| c.let_go.last().copied())
    }

    /// The places the owner let the cell go on at, in order.
    pub(crate) fn lettings_go(&self, cell: &CellId) -> &'a [Seq] {
        self.note();
        self.of_cell(cell, |c| c.let_go.as_slice())
    }

    /// The latest start of a run of the cell that finished and had a reason that goes forward.
    pub(crate) fn forward(&self, cell: &CellId) -> Option<Seq> {
        self.note();
        self.cell(cell).and_then(|c| c.forward)
    }

    /// The latest version of the block a run of the cell that finished dealing with it was told of.
    pub(crate) fn consumed(&self, cell: &CellId, block: &BlockId) -> Option<Seq> {
        self.note();
        let consumed = self.cell(cell).map(|c| &c.consumed)?;
        consumed.iter().find(|(b, _)| b == block).map(|(_, v)| *v)
    }

    /// The latest version of the block a run of the cell that finished and was not abandoned was told of.
    pub(crate) fn seen(&self, cell: &CellId, block: &BlockId) -> Option<Seq> {
        self.note();
        let seen = self.cell(cell).map(|c| &c.seen)?;
        seen.iter().find(|(b, _)| b == block).map(|(_, v)| *v)
    }

    /// The halts the cell's runs asked for as their returns were taken that no run of it that finished was given, in
    /// the order of their places.
    pub(crate) fn owed(&self, cell: &CellId) -> impl Iterator<Item = &'a Halted> + '_ {
        let owed: &'a [usize] = self.of_cell(cell, |c| c.owed.as_slice());
        owed.iter().map(|&i| {
            self.note();
            &self.records.halted[i]
        })
    }

    /// The latest versions of the questions that are the cell's and hold the work at it, in the order of their names.
    pub(crate) fn held(&self, cell: &CellId) -> impl Iterator<Item = &'a Questioned> + '_ {
        let held: &'a [usize] = self.of_cell(cell, |c| c.held.as_slice());
        held.iter().map(|&i| {
            self.note();
            &self.records.questions[i]
        })
    }

    /// Whether the halt has a result.
    pub(crate) fn done(&self, halt: HaltId) -> bool {
        self.note();
        self.index.halts.get(&halt).is_some_and(|h| h.done)
    }

    /// One of the lists the index keeps of what the run asked and was given.
    fn of_run<T>(&self, run: RunId, list: impl FnOnce(&'a RunDid) -> &'a [T]) -> &'a [T] {
        // default: a run no list names has no halts, versions put in or tellings to hand in what it has.
        self.index.did.get(&run).map_or(&[] as &[T], list)
    }

    /// The halts of the run, in the order of the list.
    pub(crate) fn halts_of(&self, run: RunId) -> impl Iterator<Item = &'a Halted> + '_ {
        let halts: &'a [usize] = self.of_run(run, |r| r.halts.as_slice());
        halts.iter().map(|&i| {
            self.note();
            &self.records.halted[i]
        })
    }

    /// The versions put in to the run, in the order of the list.
    pub(crate) fn put_in_of(&self, run: RunId) -> impl Iterator<Item = &'a PutIn> + '_ {
        let put_in: &'a [usize] = self.of_run(run, |r| r.put_in.as_slice());
        put_in.iter().map(|&i| {
            self.note();
            &self.records.put_in[i]
        })
    }

    /// The tellings of the run to hand in what it has, in the order of the list.
    pub(crate) fn hurried_of(&self, run: RunId) -> impl Iterator<Item = &'a Hurried> + '_ {
        let hurried: &'a [usize] = self.of_run(run, |r| r.hurried.as_slice());
        hurried.iter().map(|&i| {
            self.note();
            &self.records.hurried[i]
        })
    }

    /// The latest version of the block the run was told of: the one it started from, or one put in to it since.
    pub(crate) fn told(&self, run: &RunView<'a>, block: &BlockId) -> Option<Seq> {
        self.note();
        let put_in: &'a [usize] = self.of_run(run.started.run, |r| r.put_in.as_slice());
        told_of(self.records, run.started, put_in, block, None)
    }

    /// The latest version of the block the run was told of before this place: the one it started from, or one put in
    /// to it before; none where the run did not start.
    pub(crate) fn told_before(&self, run: RunId, block: &BlockId, before: Seq) -> Option<Seq> {
        self.note();
        let started = &self.records.started[self.run_at(run)?.start?];
        let put_in: &'a [usize] = self.of_run(run, |r| r.put_in.as_slice());
        told_of(self.records, started, put_in, block, Some(before))
    }

    /// The versions of the block, where it has any.
    pub(crate) fn block(&self, block: &BlockId) -> Option<Versions<'a>> {
        self.note();
        let at = self.index.blocks.get(block)?;
        Some(Versions {
            n: at.n,
            list: &at.versions,
            candidates: &at.candidates,
        })
    }

    /// Every block that has a version, with its versions, in the order of the blocks' names.
    pub(crate) fn blocks(&self) -> impl Iterator<Item = (&'a BlockId, Versions<'a>)> + '_ {
        (self.index.blocks.iter()).map(|(block, at)| {
            self.note();
            let versions = Versions {
                n: at.n,
                list: &at.versions,
                candidates: &at.candidates,
            };
            (block, versions)
        })
    }

    /// The version of the block at this position among its versions.
    pub(crate) fn raw(&self, versions: Versions<'a>, k: usize) -> Raw<'a> {
        self.note();
        raw_of(self.records, versions.list[k].write)
    }

    /// The positions, in order, of the versions of the block between these two positions, both included, that can give
    /// the block a meaning of its own: each version read through them is one entry, and the others are not read.
    pub(crate) fn candidates_between(
        &self,
        versions: Versions<'a>,
        from: usize,
        to: usize,
    ) -> impl DoubleEndedIterator<Item = usize> + '_ {
        let list: &'a [usize] = versions.candidates;
        let start = list.partition_point(|&k| k < from);
        let end = list.partition_point(|&k| k <= to).max(start);
        list[start..end].iter().map(|&k| {
            self.note();
            k
        })
    }

    /// The positions among the block's versions, in order, of those a run of the cell that finished wrote.
    pub(crate) fn wrote_by(&self, cell: &CellId, block: &BlockId) -> &'a [usize] {
        self.note();
        let wrote = self.cell(cell).and_then(|c| c.wrote.iter().find(|(b, _)| b == block));
        // default: a cell no run of which that finished wrote the block has written none of its versions.
        wrote.map_or(&[] as &[usize], |(_, list)| list.as_slice())
    }

    /// The first position below `below` of a version of the block written at this place.
    pub(crate) fn first_at(&self, versions: Versions<'a>, at: Seq, below: usize) -> Option<usize> {
        self.note();
        let list = &versions.list[..below.min(versions.list.len())];
        let i = list.partition_point(|v| v.at < at);
        (list.get(i).is_some_and(|v| v.at == at)).then_some(i)
    }

    /// The place of the latest version of the block a person wrote.
    pub(crate) fn person(&self, block: &BlockId) -> Option<Seq> {
        self.note();
        self.index.blocks.get(block).and_then(|b| b.person)
    }

    /// The pause or letting on at the latest place, the last of the list where two share it.
    pub(crate) fn latest_pause(&self) -> Option<&'a Pause> {
        self.note();
        self.index.pauses.last().map(|&i| &self.records.pauses[i])
    }

    /// The pauses and lettings on, from the latest place back.
    pub(crate) fn pauses_back(&self) -> impl Iterator<Item = &'a Pause> + '_ {
        self.index.pauses.iter().rev().map(|&i| {
            self.note();
            &self.records.pauses[i]
        })
    }
}

/// Whether the records can be those of a work: the first fault found, each kind looked for in turn and each found in
/// one pass, with the index for what one entry says of others.
pub(crate) fn check(records: &Records, index: &Index) -> Result<(), RecordFault> {
    let mut runs = BTreeSet::new();
    for s in &records.started {
        if !runs.insert(s.run) {
            return Err(RecordFault::RunTwice(s.run));
        }
    }
    let named = (records.rounds.iter().map(|r| r.run))
        .chain(records.returned.iter().map(|r| r.run))
        .chain(records.halted.iter().map(|c| c.run))
        .chain(records.finished.iter().map(|f| f.run))
        .chain(records.abandoned.iter().map(|a| a.run))
        .chain(records.put_in.iter().map(|d| d.run))
        .chain(records.hurried.iter().map(|h| h.run))
        .chain(records.questions.iter().map(|q| q.run));
    for run in named {
        if !runs.contains(&run) {
            return Err(RecordFault::UnknownRun(run));
        }
    }
    let mut finished = BTreeSet::new();
    for f in &records.finished {
        if !finished.insert(f.run) {
            return Err(RecordFault::FinishedTwice(f.run));
        }
        let mut blocks = BTreeSet::new();
        if !f.writes.iter().all(|w| blocks.insert(&w.block)) {
            return Err(RecordFault::WroteTwice(f.run));
        }
    }
    if let Some(a) = records.abandoned.iter().find(|a| finished.contains(&a.run)) {
        return Err(RecordFault::FinishedAndAbandoned(a.run));
    }
    for run in &runs {
        let at = &index.runs.runs[run];
        if at.returns.len() > at.rounds.len() {
            return Err(RecordFault::ReturnedWithoutRound(*run));
        }
    }
    let halted = |halt: &HaltId| index.halts.get(halt).is_some_and(|h| h.halted);
    let mut done = BTreeSet::new();
    for d in &records.done {
        if !halted(&d.halt) {
            return Err(RecordFault::UnknownHalt(d.halt));
        }
        if !done.insert(d.halt) {
            return Err(RecordFault::DoneTwice(d.halt));
        }
    }
    for h in &records.held {
        for halt in [h.halt, h.wait] {
            if !halted(&halt) {
                return Err(RecordFault::UnknownHalt(halt));
            }
        }
    }
    let places = records.entry_places();
    let mut seen = BTreeSet::new();
    for at in places {
        if !seen.insert(at) {
            return Err(RecordFault::PlaceTwice(at));
        }
    }
    for p in &records.put_in {
        put_in_fault(records, index, p)?;
    }
    for a in &records.answers {
        let asked = (index.questions.get(a.question.as_str()))
            .into_iter()
            .flat_map(|q| &q.versions)
            .map(|&i| &records.questions[i])
            .any(|q| q.at == a.version && !q.withdrawn && q.at < a.at);
        if !asked {
            return Err(RecordFault::AnswerNoVersion(a.at));
        }
    }
    // A reopen and the cancel before it come in turn: each reopen has a cancel after the reopen before it.
    let mut reopens = records.reopens.clone();
    reopens.sort();
    let mut cancels = records.cancels.clone();
    cancels.sort();
    for reopen in &records.reopens {
        let before = reopens[..reopens.partition_point(|at| at < reopen)].last();
        let cancel = cancels[..cancels.partition_point(|at| at < reopen)].last();
        let cancelled = cancel.is_some_and(|cancel| before.is_none_or(|before| cancel > before));
        if !cancelled {
            return Err(RecordFault::ReopenedNotCancelled(*reopen));
        }
    }
    for c in &records.halted {
        // The engine's wait for a call held is made as the call is held, which is after the run that asked for it has
        // finished.
        let waits = index.halts.get(&c.halt).is_some_and(|h| h.waited);
        let run = &index.runs.runs[&c.run];
        let finish = run.finish.map(|i| records.finished[i].at);
        let ended = finish.into_iter().chain(run.abandoned).any(|at| at < c.at);
        if ended && !waits {
            return Err(RecordFault::HaltedAfterEnd(c.halt));
        }
    }
    for f in &records.finished {
        let Some(dealt_with) = &f.dealt_with else {
            continue;
        };
        let run = &index.runs.runs[&f.run];
        let basis = run.start.map(|i| &records.started[i].basis);
        // default: a run no version put in names was given none.
        let put_in: &[usize] = index.did.get(&f.run).map_or(&[], |d| d.put_in.as_slice());
        let mut named = BTreeSet::new();
        for block in dealt_with {
            if !named.insert(block) {
                return Err(RecordFault::DealtWithTwice(f.run));
            }
            let began_with = basis.is_some_and(|b| b.contains_key(block));
            let put_in = (put_in.iter()).any(|&i| &records.put_in[i].block == block);
            if !began_with && !put_in {
                return Err(RecordFault::DealtWithUnknown(f.run));
            }
        }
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
    let mut began = run.rounds.clone();
    let mut ended: Vec<Seq> = run.returns.iter().map(|&i| records.returned[i].at).collect();
    began.sort();
    ended.sort();
    let in_round = (began.iter().enumerate()).any(|(i, b)| *b < p.at && ended.get(i).is_none_or(|e| *e > p.at));
    let gone = run.finish.is_some_and(|i| records.finished[i].at <= p.at);
    if !in_round || gone {
        return Err(RecordFault::PutInNoRound(p.at));
    }
    Ok(())
}
