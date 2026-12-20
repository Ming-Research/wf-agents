//! A work as it is now, for whoever shows it: what it does next, each cell's state, and every version of every
//! block. It is worked out with the walk's own reading of the records, so that what is shown and what is decided
//! cannot differ.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use crate::flow::{BlockId, CellId, Flow};
use crate::index::{Indexed, Raw, Versions};
use crate::records::{Cause, Outsider, Records, RunId, Seq};
use crate::room::Room;
use crate::walk::{Decision, Meanings, Walk, decide_on, read_before};

/// A work as it is now. On records that cannot be those of a work the decision says so, and the rest is what those
/// records give: to be shown for the tracing of the fault, not relied on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    /// What the work does next.
    pub decision: Decision,
    /// The cells, in the order of the walk.
    pub cells: Vec<CellView>,
    /// Every version of every block that has one, in the order they were written.
    pub blocks: BTreeMap<BlockId, Vec<VersionView>>,
}

/// A cell of a work as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellView {
    pub cell: CellId,
    /// Whether the cell's condition is met; where it is not, the cell is skipped.
    pub applies: bool,
    /// The cell's record: its latest finished run.
    pub record: Option<RunId>,
    /// The cell's run that has neither finished nor been abandoned.
    pub open: Option<OpenRun>,
    /// What is new to the cell: why it would run were the walk to reach it with nothing holding it, the results of
    /// its calls aside. It is given also for a cell that is skipped or that waits.
    pub needs: Vec<Cause>,
    /// The blocks that run the cell, in the order it lists them.
    pub runs_on: Vec<InputView>,
}

/// A run that has neither finished nor been abandoned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenRun {
    pub run: RunId,
    /// Whether a round of it is under way; it is at rest where none is.
    pub under_way: bool,
}

/// A block that runs a cell, as the cell consumed it and as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputView {
    pub block: BlockId,
    /// The block's latest version; `None` where it has none.
    pub current: Option<Seq>,
    /// The version the cell consumed; `None` where it consumed none.
    pub consumed: Option<Seq>,
    /// The version the cell last worked from: the latest of the one it consumed, one a run of it wrote and one the
    /// owner ruled on, which a message names and a cause records (design document `data-and-context`, 10).
    pub worked: Option<Seq>,
    /// The versions of the block that are new to the cell, the earliest first: later than the one it consumed,
    /// changing the block's meaning, and written by no run of the cell itself; none where the block is not new.
    pub new_versions: Vec<Seq>,
}

/// A version of a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionView {
    /// The place of the entry that wrote it, which names it.
    pub at: Seq,
    pub by: Writer,
    /// The version at which the meaning it has last changed: itself, or an earlier one; none where the block has said
    /// nothing yet, as of a first version handed in as changing nothing (design document `data-and-context`, 9).
    pub meaning: Option<Seq>,
    /// The block's value, where it is a choice.
    pub value: Option<String>,
    /// Whether it holds nothing, as its write recorded it, which a test of content reads: it has no value, and its
    /// content is empty or only whitespace.
    pub empty: bool,
    /// A judge's point the owner ruled on, as the walk reads it by the flow ([`ruled_versions`]): new to no cell from
    /// the ruling on (design document `data-and-context`, 39). Never so where read without the flow ([`versions`]).
    pub ruled: bool,
}

/// Who wrote a version of a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Writer {
    Person,
    Outside,
    /// A cell, by this run of it.
    Run(RunId),
}

/// The work as it is now, were nothing outside its records to hold it back ([`Room::FREE`]).
pub fn view(flow: &Flow, records: &Records) -> View {
    view_in(flow, records, Room::FREE)
}

/// The work as it is now, in the room the engine leaves it.
pub fn view_in(flow: &Flow, records: &Records, room: Room) -> View {
    records.with_index(|index, checked, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        let cells = (flow.cells().iter().enumerate())
            .map(|(i, cell)| {
                let record = walk.record(&cell.id);
                let open = (walk.ix().open()).find(|r| r.started.cell == cell.id).map(|r| OpenRun {
                    run: r.started.run,
                    under_way: r.under_way(),
                });
                let needs = walk.needs(i);
                let runs_on = (cell.runs_on.iter())
                    .map(|block| input(&walk, &cell.id, block))
                    .collect();
                CellView {
                    cell: cell.id.clone(),
                    applies: walk.applies(i),
                    record: record.map(|r| r.started.run),
                    open,
                    needs,
                    runs_on,
                }
            })
            .collect();
        // The records that are no work's are shown all the same, and what they decide is their fault.
        let decision = match checked.result().clone() {
            Err(fault) => Decision::Fault(fault),
            Ok(()) => decide_on(&walk, room),
        };
        View {
            decision,
            cells,
            blocks: shown(&walk.meanings, |block, v| walk.ruled(block, v)),
        }
    })
}

/// A block that runs the cell, as the cell consumed it and as it is now, as the walk reads it.
fn input(walk: &Walk<'_>, cell: &CellId, block: &BlockId) -> InputView {
    let (consumed, new) = walk.new_to(cell, block);
    InputView {
        block: block.clone(),
        current: walk.current(block).map(|v| v.at),
        consumed,
        worked: walk.worked(cell, block),
        new_versions: new.iter().map(|v| v.at).collect(),
    }
}

/// What the walk reads of one cell and of some blocks ([`seen_by`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    /// The blocks that run the cell, in the order it lists them, as the view gives them ([`CellView::runs_on`]); none
    /// where the flow has no such cell.
    pub runs_on: Vec<InputView>,
    /// The versions of each of the blocks that has one, in the order they were written, as [`ruled_versions`] gives
    /// them.
    pub blocks: BTreeMap<BlockId, Vec<VersionView>>,
}

/// What the walk reads of the cell and of these blocks, as the records stand or, where a place is given, as they stood
/// before it: what [`view`] and [`ruled_versions`] give of them on a copy of the records with only the entries before
/// it ([`Records::before`]), which is read with no copy where their index lets them be. For whoever asks of one cell and
/// a few blocks alone, as a round of the cell is entered, and so reads neither the decision nor any other block.
pub fn seen_by(flow: &Flow, records: &Records, cell: &CellId, blocks: &[&BlockId], before: Option<Seq>) -> Seen {
    records.with_index(|index, checked, _| {
        let readable = index.orderly() && checked.result().is_ok();
        let copy = OnceCell::new();
        let ix = match before {
            Some(before) => read_before(records, index, readable, before, &copy),
            None => Indexed::new(records, index),
        };
        let walk = Walk::new(flow, ix);
        let of_cell = flow.place(cell).map(|i| &flow.cells()[i]);
        // default: a cell the flow does not have runs on no block, as the view has no entry of it.
        let runs_on = of_cell.map_or_else(Vec::new, |c| {
            c.runs_on.iter().map(|block| input(&walk, cell, block)).collect()
        });
        let ruled = |block: &BlockId, v: &Raw<'_>| walk.ruled(block, v);
        let of_blocks = shown_of_blocks(&walk.meanings, blocks.iter().copied(), &ruled);
        let seen = Seen {
            runs_on,
            blocks: of_blocks,
        };
        #[cfg(debug_assertions)]
        {
            crate::index::uncounted(|| {
                let copied = before.map(|before| records.before(before));
                // default: with no place given, the records are read as they stand.
                let now = copied.as_ref().unwrap_or(records);
                let viewed = view(flow, now);
                let runs_on = (viewed.cells.into_iter()).find(|c| &c.cell == cell).map(|c| c.runs_on);
                let mut versions = ruled_versions(flow, now);
                versions.retain(|block, _| blocks.contains(&block));
                // default: a cell the view has no entry of runs on no block.
                let runs_on = runs_on.unwrap_or_default();
                assert!(
                    runs_on == seen.runs_on && versions == seen.blocks,
                    "what the walk reads of a cell through the index differs from what a copy of the records gives"
                );
            });
        }
        seen
    })
}

/// Reads the walk of the records as they stood before the place, or as they stand where none is given: through their
/// index where it lets them be read so, and else through a copy, as [`seen_by`] reads them ([`read_before`]).
fn walk_before<T>(flow: &Flow, records: &Records, before: Option<Seq>, read: impl FnOnce(&Walk<'_>) -> T) -> T {
    records.with_index(|index, checked, _| {
        let readable = index.orderly() && checked.result().is_ok();
        let copy = OnceCell::new();
        let ix = match before {
            Some(before) => read_before(records, index, readable, before, &copy),
            None => Indexed::new(records, index),
        };
        read(&Walk::new(flow, ix))
    })
}

/// What the walk reads of the blocks that run the cell, as [`seen_by`] gives them ([`Seen::runs_on`]), with no version
/// of any other block read.
pub fn runs_on(flow: &Flow, records: &Records, cell: &CellId, before: Option<Seq>) -> Vec<InputView> {
    walk_before(flow, records, before, |walk| {
        // default: a cell the flow does not have runs on no block, as the view has no entry of it.
        (flow.place(cell)).map_or_else(Vec::new, |i| {
            (flow.cells()[i].runs_on.iter())
                .map(|block| input(walk, cell, block))
                .collect()
        })
    })
}

/// The latest version of the block the cell dealt with.
pub fn consumed_version(records: &Records, cell: &CellId, block: &BlockId) -> Option<Seq> {
    records.with_index(|index, _, _| Indexed::new(records, index).consumed(cell, block))
}

pub fn consumed_version_before(records: &Records, cell: &CellId, block: &BlockId, before: Seq) -> Option<Seq> {
    crate::walk::read_then(records, Some(before), |ix| ix.consumed(cell, block))
        // default: records the index cannot read before a place are read as a copy of them with only the entries
        // before it.
        .unwrap_or_else(|| consumed_version(&records.before(before), cell, block))
}

/// Whether every applicable judge of this submission passed its current version. A verdict after a
/// dialogue can use the submission the judge covered earlier. An owner's ruling takes the place of the
/// judge's latest verdict on the submission it covered.
pub fn reviews_cover(flow: &Flow, records: &Records, check: &CellId, submission: &BlockId) -> bool {
    let Some(version) = latest_version(records, submission, None) else {
        return false;
    };
    let judges = crate::walk::judges(flow, records, check, submission);
    !judges.is_empty()
        && judges.iter().all(|judge| {
            let Some(cell) = flow.place(&judge.cell).map(|place| &flow.cells()[place]) else {
                return false;
            };
            !cell.verdicts.is_empty()
                && cell.verdicts.iter().all(|(verdict, rule)| {
                    let Some(at) = latest_version(records, verdict, None) else {
                        return false;
                    };
                    let Some(value) = version_view(records, verdict, at) else {
                        return false;
                    };
                    if value.value.as_deref().is_none_or(|value| value == rule.fails) {
                        return false;
                    }
                    let judged_at = match value.by {
                        Writer::Run(run) => records.finish_of(run).map(|finished| finished.at),
                        Writer::Person => latest_by_cell(flow, records, verdict, &cell.id, Some(at)),
                        Writer::Outside => None,
                    };
                    judged_at.is_some_and(|at| {
                        consumed_version_before(records, &cell.id, submission, Seq(at.0 + 1)) == Some(version)
                    })
                })
        })
}

/// The versions of these blocks as [`seen_by`] gives them, each from the place given with it on: the first with its
/// meaning read back to the latest version that gave the block one, and each after it as [`seen_by`] reads it, so that
/// what is read grows with the versions given, not the block's history; every version of a block given with none. A
/// block with no version from the place on is given none, and one with no version at all is left out, as there.
pub fn versions_from(
    flow: &Flow,
    records: &Records,
    blocks: &[(&BlockId, Option<Seq>)],
    before: Option<Seq>,
) -> BTreeMap<BlockId, Vec<VersionView>> {
    walk_before(flow, records, before, |walk| {
        let ruled = |block: &BlockId, v: &Raw<'_>| walk.ruled(block, v);
        let meanings = &walk.meanings;
        (blocks.iter())
            .filter_map(|&(block, from)| {
                let b = meanings.ix.block(block)?;
                // default: a block given with no place is read from its first version.
                let first = from.map_or(0, |from| meanings.ix.first_from(b, from));
                // The meaning the version before the first has, read back to the latest that gave one.
                let mut meaning = first.checked_sub(1).and_then(|k| meanings.meaning(block, b, k));
                let shown = (first..b.count())
                    .map(|k| {
                        let v = meanings.ix.raw(b, k);
                        if meanings.gives(block, b, k) {
                            meaning = Some(v.at);
                        }
                        VersionView {
                            at: v.at,
                            by: writer(&v),
                            meaning,
                            value: v.value.map(str::to_string),
                            empty: v.empty,
                            ruled: ruled(block, &v),
                        }
                    })
                    .collect();
                Some((block.clone(), shown))
            })
            .collect()
    })
}

/// The place of the block's latest version a run of the cell wrote, as the records stood before the place or stand:
/// read back from the block's latest version through the index kept of the records, each version read counted, so
/// that what is read grows with the versions written since the cell last wrote it. None where no run of it did.
pub fn latest_by_cell(
    flow: &Flow,
    records: &Records,
    block: &BlockId,
    cell: &CellId,
    before: Option<Seq>,
) -> Option<Seq> {
    walk_before(flow, records, before, |walk| {
        let ix = &walk.meanings.ix;
        let b = ix.block(block)?;
        (0..b.count())
            .rev()
            .map(|k| ix.raw(b, k))
            .find(|v| (v.by.and_then(|run| ix.run(run))).is_some_and(|run| &run.started.cell == cell))
            .map(|v| v.at)
    })
}

/// The place of the block's latest version that is a judge's point the owner ruled on, as [`seen_by`] marks them
/// ([`VersionView::ruled`]), as the records stood before the place or stand: of each judge whose verdict the block is
/// the dialogue of, its latest version of the block before the owner's latest ruling of the verdict, read back from that
/// ruling. None of a block that is no judge's dialogue, or where no point was ruled on.
pub fn latest_ruled(flow: &Flow, records: &Records, block: &BlockId, before: Option<Seq>) -> Option<Seq> {
    let judges: Vec<(&CellId, &BlockId)> = (flow.cells().iter())
        .flat_map(|judge| (judge.verdicts.iter()).map(move |(verdict, of)| (&judge.id, verdict, &of.dialogue)))
        .filter(|(_, _, dialogue)| *dialogue == block)
        .map(|(judge, verdict, _)| (judge, verdict))
        .collect();
    if judges.is_empty() {
        return None;
    }
    walk_before(flow, records, before, |walk| {
        let ix = &walk.meanings.ix;
        let b = ix.block(block)?;
        (judges.iter())
            .filter_map(|(judge, verdict)| {
                let ruling = ix.person(verdict)?;
                (0..ix.first_from(b, ruling))
                    .rev()
                    .map(|k| ix.raw(b, k))
                    .find(|v| (v.by.and_then(|run| ix.run(run))).is_some_and(|run| &run.started.cell == *judge))
                    .map(|v| v.at)
            })
            .max()
    })
}

/// The place of the block's version this many from the latest, the latest being the first, as the records stood before
/// the place or stand, read through the index kept of the records. None where the block has fewer versions.
pub fn version_from_end(flow: &Flow, records: &Records, block: &BlockId, n: usize, before: Option<Seq>) -> Option<Seq> {
    walk_before(flow, records, before, |walk| {
        let ix = &walk.meanings.ix;
        let b = ix.block(block)?;
        let k = b.count().checked_sub(n)?;
        Some(ix.raw(b, k).at)
    })
}

/// Every version of every block that has one, in the order they were written, read from the records alone, with no
/// flow.
pub fn versions(records: &Records) -> BTreeMap<BlockId, Vec<VersionView>> {
    records.with_index(|index, _, _| shown(&Meanings::new(Indexed::new(records, index), None), |_, _| false))
}

/// The versions of each block as the walk reads them by the flow, each judge's point the owner ruled on marked, as
/// what reads which versions are new to a cell must take them.
pub fn ruled_versions(flow: &Flow, records: &Records) -> BTreeMap<BlockId, Vec<VersionView>> {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        shown(&walk.meanings, |block, v| walk.ruled(block, v))
    })
}

/// The versions of these blocks as the walk reads them by the flow, each judge's point the owner ruled on marked, as
/// [`ruled_versions`] gives them of every block, read through the records' index from these blocks' versions alone:
/// what a page that shows some of a work's blocks reads. A block with no version is left out, as there.
pub fn ruled_versions_of_blocks(
    flow: &Flow,
    records: &Records,
    blocks: &[BlockId],
) -> BTreeMap<BlockId, Vec<VersionView>> {
    records.with_index(|index, _, _| {
        let walk = Walk::new(flow, Indexed::new(records, index));
        shown_of_blocks(&walk.meanings, blocks, &|block, v| walk.ruled(block, v))
    })
}

/// The versions of these blocks read from the records alone, with no flow, as [`versions`] gives them of every block.
pub fn versions_of_blocks(records: &Records, blocks: &[BlockId]) -> BTreeMap<BlockId, Vec<VersionView>> {
    records.with_index(|index, _, _| {
        let meanings = Meanings::new(Indexed::new(records, index), None);
        shown_of_blocks(&meanings, blocks, &|_, _| false)
    })
}

/// A page of a block's versions that hold something ([`version_page`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionPage {
    /// Its versions, in the order they were written.
    pub versions: Vec<PagedVersion>,
    /// How many versions that hold something come before them.
    pub earlier: u64,
    /// How many versions the block has.
    pub count: u64,
}

/// A version on a page of its block's versions, with its number among them, counted from one, and the number of the
/// first version written at the place of its meaning, where it has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PagedVersion {
    pub number: u64,
    pub version: VersionView,
    pub meaning: Option<u64>,
}

/// The latest `count` versions of the block that hold something and are numbered below `below`, or of all where none
/// is given, as [`ruled_versions_of_blocks`] gives them where the flow is given, else as [`versions_of_blocks`] does,
/// with how many that hold something come before them and how many the block has: read through the records' index from
/// the page's versions alone ([`Indexed::page_of`]), each with its meaning read back and that meaning's number found by
/// halving, not from every version of the block. None where the block has no version.
pub fn version_page(
    flow: Option<&Flow>,
    records: &Records,
    block: &BlockId,
    below: Option<u64>,
    count: usize,
) -> Option<VersionPage> {
    records.with_index(|index, _, _| {
        read_meanings(flow, records, index, |meanings, ruled| {
            let b = meanings.ix.block(block)?;
            let (page, earlier) = meanings.ix.page_of(b, below, count);
            let versions = (page.into_iter())
                .map(|k| {
                    let version = view_of(meanings, block, b, k, &ruled);
                    let meaning = (version.meaning)
                        .and_then(|at| meanings.ix.first_at(b, at, b.count()))
                        .map(|first| first as u64 + 1);
                    PagedVersion {
                        number: k as u64 + 1,
                        version,
                        meaning,
                    }
                })
                .collect();
            Some(VersionPage {
                versions,
                earlier: earlier as u64,
                count: b.count() as u64,
            })
        })
    })
}

/// The first version of the block written at this place, as [`ruled_versions_of_blocks`] gives it where the flow is
/// given, else as [`versions_of_blocks`] does, with its number among the block's versions and its meaning's, as a page
/// of the block's versions gives them ([`version_page`]): read through the records' index by halving, with its meaning
/// read back. None where no version of the block was written there.
pub fn version_at_place(flow: Option<&Flow>, records: &Records, block: &BlockId, at: Seq) -> Option<PagedVersion> {
    records.with_index(|index, _, _| {
        read_meanings(flow, records, index, |meanings, ruled| {
            let b = meanings.ix.block(block)?;
            let k = meanings.ix.first_at(b, at, b.count())?;
            let version = view_of(meanings, block, b, k, &ruled);
            let meaning = (version.meaning)
                .and_then(|at| meanings.ix.first_at(b, at, b.count()))
                .map(|first| first as u64 + 1);
            Some(PagedVersion {
                number: k as u64 + 1,
                version,
                meaning,
            })
        })
    })
}

/// The place of the latest version of the block written at or before the place `through` that holds something, as its
/// write recorded it, whoever wrote it: read through the records' index by halving, not from every version of the
/// block. None where the block has no such version.
pub fn latest_holding(records: &Records, block: &BlockId, through: Seq) -> Option<Seq> {
    records.with_index(|index, _, _| {
        let ix = Indexed::new(records, index);
        let versions = ix.block(block)?;
        ix.latest_holding(versions, through)
    })
}

/// The version the write at this position of the records' list of writes wrote, as [`ruled_versions_of_blocks`] gives
/// it where the flow is given, else as [`versions_of_blocks`] does: named by the write, read through the records'
/// index with its meaning read back, not from every version of its block. None where there is no such write.
pub fn written_version(flow: Option<&Flow>, records: &Records, i: usize) -> Option<VersionView> {
    let block = &records.written.get(i)?.block;
    records.with_index(|index, _, _| {
        read_meanings(flow, records, index, |meanings, ruled| {
            let b = meanings.ix.block(block)?;
            let k = meanings.ix.written_at(b, i)?;
            Some(view_of(meanings, block, b, k, &ruled))
        })
    })
}

/// Reads the records through the meanings the walk of `flow` gives their versions, with which are a judge's points the
/// owner ruled on, where a flow is given; else through the meanings the records alone give, none ruled on.
fn read_meanings<T>(
    flow: Option<&Flow>,
    records: &Records,
    index: &crate::index::Index,
    read: impl FnOnce(&Meanings<'_>, &dyn Fn(&BlockId, &Raw<'_>) -> bool) -> T,
) -> T {
    match flow {
        Some(flow) => {
            let walk = Walk::new(flow, Indexed::new(records, index));
            read(&walk.meanings, &|block, v| walk.ruled(block, v))
        }
        None => {
            let meanings = Meanings::new(Indexed::new(records, index), None);
            read(&meanings, &|_, _| false)
        }
    }
}

/// The versions the run wrote, by block, each block's in the order they were written, as [`ruled_versions_of_blocks`]
/// gives them where the flow is given, else as [`versions_of_blocks`] does: the versions its finish wrote, each named by
/// its write, and, of `answers`, the blocks whose versions answer the questions of a cell's run, each version written
/// from outside in the window of a question the run's own agent asked, from the question to the next question or answer
/// of the work. Read through the records' index from the run's own versions alone, each with its meaning read back
/// through the versions written with their meaning unchanged before it, not from every version of the blocks.
pub fn run_versions(
    flow: Option<&Flow>,
    records: &Records,
    run: RunId,
    answers: &[BlockId],
) -> BTreeMap<BlockId, Vec<VersionView>> {
    records.with_index(|index, _, _| {
        let ix = Indexed::new(records, index);
        let finished = ix.run(run).and_then(|view| view.finished);
        // The windows of the run's own questions, worked out once for every block of answers.
        let windows = (!answers.is_empty()).then(|| ix.asked_windows(run));
        let mut blocks: Vec<&BlockId> = (finished.into_iter())
            .flat_map(|finished| finished.writes.iter().map(|write| &write.block))
            .chain(answers)
            .collect();
        blocks.sort();
        blocks.dedup();
        match flow {
            Some(flow) => {
                let walk = Walk::new(flow, Indexed::new(records, index));
                wrote_by(
                    &walk.meanings,
                    &blocks,
                    run,
                    answers,
                    windows.as_deref(),
                    &|block, v| walk.ruled(block, v),
                )
            }
            None => {
                let meanings = Meanings::new(Indexed::new(records, index), None);
                wrote_by(&meanings, &blocks, run, answers, windows.as_deref(), &|_, _| false)
            }
        }
    })
}

/// The versions of these blocks the run wrote ([`run_versions`]), with the meaning each has, the blocks of `answers`
/// read in the windows of the run's own questions (`windows`); `ruled` says which are a judge's points the owner ruled
/// on. A block it wrote no version of is left out.
fn wrote_by(
    meanings: &Meanings<'_>,
    blocks: &[&BlockId],
    run: RunId,
    answers: &[BlockId],
    windows: Option<&[(Seq, Option<Seq>)]>,
    ruled: &impl Fn(&BlockId, &Raw<'_>) -> bool,
) -> BTreeMap<BlockId, Vec<VersionView>> {
    (blocks.iter())
        .filter_map(|block| {
            let b = meanings.ix.block(block)?;
            let wrote = meanings
                .ix
                .wrote_of(block, b, run, windows.filter(|_| answers.contains(*block)));
            let views: Vec<VersionView> = (wrote.into_iter())
                .map(|k| view_of(meanings, block, b, k, ruled))
                .collect();
            (!views.is_empty()).then(|| ((*block).clone(), views))
        })
        .collect()
}

/// Every version of each of these blocks that has one, with the meaning each has, for whoever shows them; `ruled` says
/// which are a judge's points the owner ruled on.
fn shown_of_blocks<'b>(
    meanings: &Meanings<'_>,
    blocks: impl IntoIterator<Item = &'b BlockId>,
    ruled: &impl Fn(&BlockId, &Raw<'_>) -> bool,
) -> BTreeMap<BlockId, Vec<VersionView>> {
    (blocks.into_iter())
        .filter_map(|block| {
            let b = meanings.ix.block(block)?;
            Some((block.clone(), shown_of(meanings, block, b, ruled)))
        })
        .collect()
}

/// Every version of every block, with the meaning each has, for whoever shows them; `ruled` says which are a judge's
/// points the owner ruled on.
fn shown(meanings: &Meanings<'_>, ruled: impl Fn(&BlockId, &Raw<'_>) -> bool) -> BTreeMap<BlockId, Vec<VersionView>> {
    (meanings.ix.blocks())
        .map(|(block, b)| (block.clone(), shown_of(meanings, block, b, &ruled)))
        .collect()
}

/// Every version of the block, with the meaning each has, for whoever shows them; `ruled` says which are a judge's
/// points the owner ruled on.
fn shown_of<'a>(
    meanings: &Meanings<'a>,
    block: &BlockId,
    b: Versions<'a>,
    ruled: &impl Fn(&BlockId, &Raw<'_>) -> bool,
) -> Vec<VersionView> {
    let ix = &meanings.ix;
    // Read from the first version on, the meaning each has is the latest that gave one.
    let mut meaning = None;
    (0..b.count())
        .map(|k| {
            let v = ix.raw(b, k);
            if meanings.gives(block, b, k) {
                meaning = Some(v.at);
            }
            VersionView {
                at: v.at,
                by: writer(&v),
                meaning,
                value: v.value.map(str::to_string),
                empty: v.empty,
                ruled: ruled(block, &v),
            }
        })
        .collect()
}

/// The places of the block's versions, in the order they were written, as the records stand or, where a place is
/// given, of those written before it: what [`versions`] gives of the block on a copy of the records with only the
/// entries before the place, read through their index with no copy. Built with debug assertions, as the tests are,
/// what is read is held to what a copy gives.
pub fn version_places(records: &Records, block: &BlockId, before: Option<Seq>) -> Vec<Seq> {
    let places: Vec<Seq> = records.with_index(|index, _, _| {
        let versions = index.version_places(block, before);
        versions.iter().map(|v| v.at).collect()
    });
    #[cfg(debug_assertions)]
    {
        crate::index::uncounted(|| {
            assert!(
                places == copied_places(records, block, before),
                "the places of {block}'s versions"
            );
        });
    }
    places
}

/// The number among the block's versions, in the order they were written and counted from one, of the first version
/// written at this place, as a page of the block's versions numbers it: at a place a person's or the outside's write
/// and a run's share, the former's. Found by halving the versions the index kept of the records holds of the block;
/// none where no version of the block was written there.
pub fn first_version_number(records: &Records, block: &BlockId, at: Seq) -> Option<u64> {
    records.with_index(|index, _, _| {
        let versions = index.version_places(block, None);
        let i = versions.partition_point(|v| v.at < at);
        crate::index::count_entries(1);
        (versions.get(i)).filter(|v| v.at == at).map(|_| i as u64 + 1)
    })
}

/// The number of the block's version written at this place, as [`Records::number`] gives it, found by halving the
/// versions the index kept of the records holds of the block, with no reading of every entry: none where no version of
/// the block was written there. Built with debug assertions, as the tests are, it is held to what `Records::number`
/// gives.
pub fn version_number(records: &Records, block: &BlockId, at: Seq) -> Option<u64> {
    let number = records.with_index(|index, _, _| {
        let versions = index.version_places(block, None);
        // default: a place no version of the block was written at has no number, as `Records::number` says.
        versions.binary_search_by_key(&at, |v| v.at).ok().map(|i| i as u64 + 1)
    });
    #[cfg(debug_assertions)]
    {
        crate::index::uncounted(|| {
            assert!(
                number == records.number(block, at),
                "the number of {block}'s version at {}",
                at.0
            );
        });
    }
    number
}

/// The place of the block's latest version, as the records stand or, where a place is given, of those written before
/// it ([`version_places`]), found with no copy of the records and no reading of its earlier versions.
pub fn latest_version(records: &Records, block: &BlockId, before: Option<Seq>) -> Option<Seq> {
    let latest = records.with_index(|index, _, _| index.version_places(block, before).last().map(|v| v.at));
    #[cfg(debug_assertions)]
    {
        crate::index::uncounted(|| {
            assert!(
                latest == latest_copied(records, block, before),
                "the latest version of {block}"
            );
        });
    }
    latest
}

/// The place of the block's latest version on a copy of the records with only the entries before the place, or on the
/// records as they stand: what [`latest_version`] is held to, in a build with debug assertions. Of records that hold
/// every entry, at a place at or before their next place, the copy is the one kept with the records' index for that
/// place, made once while the index lives, as the check of what a run was told reads it (`Checked::copy_before`):
/// entries added later take later places, so the copy stays the records before the place, and an entry added out of
/// order builds the index anew and drops its copies. Its versions are read through its index built anew, as
/// [`versions_of_blocks`] reads a copy's. Of records held from a place on, and at a place further on, a copy is made at
/// each call ([`copied_places`]).
#[cfg(debug_assertions)]
fn latest_copied(records: &Records, block: &BlockId, before: Option<Seq>) -> Option<Seq> {
    // The records' latest place is read only of records that hold every entry, which it reads where no index is kept.
    let at_or_before_next = |at: &Seq| records.latest_place().is_some_and(|latest| at.0 <= latest.0 + 1);
    let kept = before.filter(|at| records.holds_every_entry() && at_or_before_next(at));
    let Some(at) = kept else {
        return copied_places(records, block, before).last().copied();
    };
    records.with_index(|_, checked, _| {
        let copy = checked.copy_before(at);
        let (copy, index) = &*copy;
        let meanings = Meanings::new(Indexed::new(copy, index), None);
        let versions = shown_of_blocks(&meanings, std::slice::from_ref(block), &|_, _| false);
        // default: a block with no version has no latest.
        versions.get(block).and_then(|all| all.last()).map(|v| v.at)
    })
}

/// The place of the block's latest version a person or the outside wrote, where one did, as the index kept of the records
/// finds it: of a block no run writes, its latest version.
pub fn latest_written(records: &Records, block: &BlockId) -> Option<Seq> {
    records.with_index(|index, _, _| index.latest_written(block))
}

/// How many versions the block has, as [`versions`] counts them, read through the index of the records with no reading
/// of the versions.
pub fn version_count(records: &Records, block: &BlockId) -> usize {
    let count = records.with_index(|index, _, _| index.version_places(block, None).len());
    #[cfg(debug_assertions)]
    {
        crate::index::uncounted(|| {
            assert!(
                count == copied_places(records, block, None).len(),
                "the count of {block}'s versions"
            );
        });
    }
    count
}

/// The block's version written at this place, as [`versions`] gives it, read through the index of the records: of its
/// other versions, only those its meaning is read back through are read. None where the block has no version written
/// there. Built with debug assertions, as the tests are, it is held to what [`versions`] gives of the block, read of
/// the block alone ([`versions_of_blocks`]).
pub fn version_view(records: &Records, block: &BlockId, at: Seq) -> Option<VersionView> {
    let view = records.with_index(|index, _, _| {
        let meanings = Meanings::new(Indexed::new(records, index), None);
        let b = meanings.ix.block(block)?;
        let k = meanings.ix.first_at(b, at, b.count())?;
        Some(view_of(&meanings, block, b, k, &|_, _| false))
    });
    #[cfg(debug_assertions)]
    {
        crate::index::uncounted(|| {
            let alone = versions_of_blocks(records, std::slice::from_ref(block));
            let of = (alone.get(block)).and_then(|all| all.iter().find(|v| v.at == at));
            assert!(view.as_ref() == of, "the version of {block} at {at:?}");
        });
    }
    view
}

/// Who wrote a block's version at this place, without reading its meaning or its content.
pub fn version_writer(records: &Records, block: &BlockId, at: Seq) -> Option<Writer> {
    records.with_index(|index, _, _| {
        let indexed = Indexed::new(records, index);
        let versions = indexed.block(block)?;
        let position = indexed.first_at(versions, at, versions.count())?;
        Some(writer(&indexed.raw(versions, position)))
    })
}

/// The version of the block at this position among its versions, with the meaning it has, for whoever shows it; `ruled`
/// says whether it is a judge's point the owner ruled on.
fn view_of<'a>(
    meanings: &Meanings<'a>,
    block: &BlockId,
    b: Versions<'a>,
    k: usize,
    ruled: &impl Fn(&BlockId, &Raw<'_>) -> bool,
) -> VersionView {
    let v = meanings.ix.raw(b, k);
    VersionView {
        at: v.at,
        by: writer(&v),
        meaning: meanings.meaning(block, b, k),
        value: v.value.map(str::to_string),
        empty: v.empty,
        ruled: ruled(block, &v),
    }
}

/// Who wrote the version.
fn writer(v: &Raw<'_>) -> Writer {
    match (v.by, v.outsider) {
        (Some(run), _) => Writer::Run(run),
        (None, Some(Outsider::Outside)) => Writer::Outside,
        (None, _) => Writer::Person,
    }
}

/// What [`versions`] gives of the block's places on a copy of the records with only the entries before the place, or on
/// the records as they stand: what the readings with no copy are held to, in a build with debug assertions. The block's
/// versions are read alone ([`versions_of_blocks`]), which a test holds to what the reading of every block gives of it.
#[cfg(debug_assertions)]
fn copied_places(records: &Records, block: &BlockId, before: Option<Seq>) -> Vec<Seq> {
    let copied = before.map(|before| records.before(before));
    // default: with no place given, the records are read as they stand.
    let versions = versions_of_blocks(copied.as_ref().unwrap_or(records), std::slice::from_ref(block));
    let of_block = versions.get(block);
    // default: a block with no version has no places.
    of_block.map_or_else(Vec::new, |all| all.iter().map(|v| v.at).collect())
}
