//! A work as it is now, for whoever shows it: what it does next, each cell's state, and every version of every
//! block. It is worked out with the walk's own reading of the records, so that what is shown and what is decided
//! cannot differ.

use std::collections::BTreeMap;

use crate::flow::{BlockId, CellId, Flow};
use crate::index::{Indexed, Raw};
use crate::records::{Cause, Outsider, Records, RunId, Seq};
use crate::room::Room;
use crate::walk::{Decision, Meanings, Walk, decide_on};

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
                    .map(|block| {
                        let (consumed, new) = walk.new_to(&cell.id, block);
                        InputView {
                            block: block.clone(),
                            current: walk.current(block).map(|v| v.at),
                            consumed,
                            worked: walk.worked(&cell.id, block),
                            new_versions: new.iter().map(|v| v.at).collect(),
                        }
                    })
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

/// Every version of every block, with the meaning each has, for whoever shows them; `ruled` says which are a judge's
/// points the owner ruled on.
fn shown(meanings: &Meanings<'_>, ruled: impl Fn(&BlockId, &Raw<'_>) -> bool) -> BTreeMap<BlockId, Vec<VersionView>> {
    let ix = &meanings.ix;
    (ix.blocks())
        .map(|(block, b)| {
            // Read from the first version on, the meaning each has is the latest that gave one.
            let mut meaning = None;
            let versions = (0..b.count())
                .map(|k| {
                    let v = ix.raw(b, k);
                    if meanings.gives(block, b, k) {
                        meaning = Some(v.at);
                    }
                    VersionView {
                        at: v.at,
                        by: match (v.by, v.outsider) {
                            (Some(run), _) => Writer::Run(run),
                            (None, Some(Outsider::Outside)) => Writer::Outside,
                            (None, _) => Writer::Person,
                        },
                        meaning,
                        value: v.value.map(str::to_string),
                        empty: v.empty,
                        ruled: ruled(block, &v),
                    }
                })
                .collect();
            (block.clone(), versions)
        })
        .collect()
}
