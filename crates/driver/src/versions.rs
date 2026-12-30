//! Which version of its flow each work is on, as the driver holds it (design tree, `engine/flow-versions`).
//!
//! As the driver opens, it keeps the version of each flow it is given, as its files and its outline, and reads the
//! outline of every version kept: what reading a work on one needs, for no version but the installed one is compiled.
//! A work's records are read through each of its moves in turn (decision `a-move-is-read-through-the-renumberings`).
//! A work that ended stays on the version it ended on, and is held by its end alone where that version is not the one
//! installed; every other work is put on the installed version. The driver does not start while the installed table
//! of earlier ids would misread a version a work is on.

use std::collections::BTreeMap;
use std::sync::Arc;

use decide::{BlockId, CellId, End, Reading, Records, Seq};
use flow::outline::OutlinedCell;
use flow::{Compiled, Outline};
use store::{KeptFlow, Storage, WorkNumber};
use work::{Taken, Work};

/// The version installed of a flow, as the driver opened with it: the flow compiled, the version its files make, and
/// its outline.
#[derive(Clone)]
pub(crate) struct Installed {
    pub(crate) flow: Arc<Compiled>,
    pub(crate) version: String,
    pub(crate) outline: Arc<Outline>,
}

impl Installed {
    /// A work on this version.
    pub(crate) fn on(&self) -> On {
        On::Installed {
            version: self.version.clone(),
            outline: self.outline.clone(),
        }
    }
}

/// The version of its flow a work is on, as the driver holds it (decision `a-work-that-ended-stays-on-its-version`).
#[derive(Clone, Debug)]
pub enum On {
    /// The version installed, which decides the work.
    Installed { version: String, outline: Arc<Outline> },
    /// An earlier version, on which the work ended so: its outline alone is held, no flow decides the work, and its
    /// cells read on the installed version as `reading` says.
    Earlier {
        version: String,
        outline: Arc<Outline>,
        end: End,
        reading: Reading,
    },
    /// None kept: the work ended so before the engine kept versions.
    NotKept { end: End },
}

impl On {
    /// A work on the version installed that the flow is: as whoever reads a work beside the driver holds it.
    pub fn installed_flow(flow: &Compiled) -> On {
        On::Installed {
            version: work::version_of(&flow.files).version,
            outline: Arc::new(Outline::of(flow)),
        }
    }

    /// The outline of the version the work is on; none where it is on none kept.
    pub fn outline(&self) -> Option<&Outline> {
        match self {
            On::Installed { outline, .. } | On::Earlier { outline, .. } => Some(outline),
            On::NotKept { .. } => None,
        }
    }

    /// Whether the version the work is on is of a flow whose items stand at a root ([`Outline::root`]): each stands
    /// there rightly, and needs no item over it. False where it is on none kept.
    pub fn stands_at_root(&self) -> bool {
        self.root_role().is_some()
    }

    pub fn root_role(&self) -> Option<flow::Root> {
        self.outline()?.root
    }

    pub fn architect(&self) -> bool {
        self.root_role() == Some(flow::Root::Architect)
    }

    /// The version the work is on; none where it is on none kept.
    pub fn version(&self) -> Option<&str> {
        match self {
            On::Installed { version, .. } | On::Earlier { version, .. } => Some(version),
            On::NotKept { .. } => None,
        }
    }

    /// Whether the installed version decides the work.
    pub fn installed(&self) -> bool {
        matches!(self, On::Installed { .. })
    }

    /// How the work ended, where no flow decides it now; none for a work on the installed version, which the walk
    /// decides.
    pub fn end(&self) -> Option<End> {
        match self {
            On::Installed { .. } => None,
            On::Earlier { end, .. } | On::NotKept { end } => Some(*end),
        }
    }

    /// How the cells of a work on an earlier version read on the installed one.
    pub fn reading(&self) -> Option<&Reading> {
        match self {
            On::Earlier { reading, .. } => Some(reading),
            On::Installed { .. } | On::NotKept { .. } => None,
        }
    }
}

/// What a table of earlier ids installed would misread of a version a work is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Misread {
    /// The installed table does not begin with the version's whole table: a renumbering it holds was rewritten.
    Rewritten,
    /// It reads these cells of the version as the one cell `reads_as`.
    TwoAsOne { cells: Vec<CellId>, reads_as: CellId },
    /// It reads the cell of the version as `reads_as`, which the installed flow neither has nor took out.
    Lost { cell: CellId, reads_as: CellId },
}

/// Keeps the version of the flow, as its files and its outline, where the store does not keep it already, and gives it
/// as installed.
pub(crate) fn keep(store: &mut dyn Storage, flow: Compiled) -> Result<Installed, store::Fault> {
    let version = work::version_of(&flow.files);
    let outline = Outline::of(&flow);
    let files = (flow.files.iter())
        .map(|(path, text)| {
            // default: if the version's table lacks a file, the digest is computed from the file's own text, which is
            // the same value.
            let digest = version.files.get(path).cloned().unwrap_or_else(|| work::digest(text));
            (path.clone(), (digest, text.clone()))
        })
        .collect();
    store.keep_flow(&KeptFlow {
        version: version.version.clone(),
        name: flow.name.clone(),
        files,
        outline: outline.to_json(),
    })?;
    Ok(Installed {
        flow: Arc::new(flow),
        version: version.version,
        outline: Arc::new(outline),
    })
}

/// The outline of each version of a flow the store keeps, by the version.
pub(crate) type Outlines = BTreeMap<String, Arc<Outline>>;

/// The outline of every version the store keeps, by the version, or the version whose outline does not read, with why.
pub(crate) fn outlines(store: &dyn Storage) -> Result<Outlines, crate::Fault> {
    let mut outlines = BTreeMap::new();
    for kept in store.outlines().map_err(crate::Fault::Store)? {
        let outline = Outline::from_json(&kept.outline).map_err(|why| crate::Fault::Outline {
            version: kept.version.clone(),
            why,
        })?;
        outlines.insert(kept.version, Arc::new(outline));
    }
    Ok(outlines)
}

/// The versions of its flow a work was on, each from the place of its entry (module `work::flows`), for reading what ran
/// at a place by the version it ran on (principle the-past-as-it-ran). The records name a cell as the version the work is
/// on now names it, so the cells of an earlier version are found by the names they read as now, through the
/// renumberings since ([`flow::reading`]).
pub struct WasOn<'a> {
    /// The version the work is on, by its outline: none where it is on none kept.
    now: Option<&'a Outline>,
    /// The place of the entry that put the work on the version it is on; none where it has no entry, as a work the store
    /// kept before versions were, which is read as on it throughout.
    now_from: Option<Seq>,
    /// The place of the first entry that names a version: what began at or before it was on none, the work being kept
    /// before versions were, or put on one only then.
    named_from: Option<Seq>,
    /// Each earlier version kept, in order, from the place of its entry, with its cells by the names they read as now;
    /// none where the outlines passed are not one for each such entry, which a version the store lacks makes (the
    /// opening faults one, `versions::read`), and where what ran before the version the work is on reads as
    /// [`RoundLine::Unreadable`].
    earlier: Option<Vec<PastVersion<'a>>>,
}

struct PastVersion<'a> {
    from: Seq,
    outline: &'a Outline,
    cells: BTreeMap<CellId, &'a OutlinedCell>,
}

/// The line a round ran in, as the version the work was on as the round began puts its cell (principle
/// `the-past-as-it-ran`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoundLine {
    /// The cell is an agent's, on this line.
    Line { name: String, reads_only: Option<bool> },
    /// The cell is an engine's own act, which runs on no line.
    Engine,
    /// The work's records are from before versions were kept, and no version places their cells: it is on none kept, or
    /// the round began before the first version it was put on.
    BeforeVersions,
    /// The version the work was on there cannot say: it is not kept, or it has no cell of this id. A defect of the
    /// engine, not a state of the history: a work with such a round is held at fault.
    Unreadable,
}

impl RoundLine {
    /// The line of an agent's cell; none for every other.
    pub fn line(&self) -> Option<&str> {
        match self {
            RoundLine::Line { name, .. } => Some(name),
            RoundLine::Engine | RoundLine::BeforeVersions | RoundLine::Unreadable => None,
        }
    }

    /// The line of a cell a flow places, of the one version, or an engine's act where it has none.
    pub fn of(line: Option<String>) -> RoundLine {
        // default: a cell the outline places on no line is an engine's own act, which is what none says of it.
        line.map_or(RoundLine::Engine, |name| RoundLine::Line { name, reads_only: None })
    }

    /// The read-only rule of this round's line, where its version kept one.
    pub fn reads_only(&self) -> Option<bool> {
        match self {
            RoundLine::Line { reads_only, .. } => *reads_only,
            _ => None,
        }
    }

    /// Places a cell on the line and permissions of the outline that supplied it.
    pub(crate) fn in_outline(cell: &OutlinedCell, outline: &Outline) -> RoundLine {
        match &cell.line {
            Some(name) => RoundLine::Line {
                name: name.clone(),
                reads_only: if cell.messages_only {
                    Some(true)
                } else {
                    outline
                        .lines
                        .iter()
                        .find(|line| line.name == *name)
                        .and_then(|line| line.reads_only)
                },
            },
            None => RoundLine::Engine,
        }
    }
}

impl<'a> WasOn<'a> {
    /// The versions the work was on, of its entries and the outlines of the versions kept: `now`, of the version it is
    /// on, and `passed`, of each entry before its last that names a version, in order, as the driver reads them.
    pub fn of(work: &'a Work, now: Option<&'a Outline>, passed: &'a [Arc<Outline>]) -> WasOn<'a> {
        let before = work.flows.len().saturating_sub(1);
        let entries: Vec<Seq> = (work.flows[..before].iter())
            .filter(|on| on.version.is_some())
            .map(|on| on.at)
            .collect();
        let earlier = match now {
            Some(now) if entries.len() == passed.len() => Some(
                (entries.into_iter().zip(passed))
                    .map(|(from, was)| {
                        let reading = flow::reading(now, was.earlier_ids.len());
                        let cells: BTreeMap<CellId, &OutlinedCell> =
                            (was.cells.iter()).map(|cell| (reading.cell(&cell.id), cell)).collect();
                        PastVersion {
                            from,
                            outline: was,
                            cells,
                        }
                    })
                    .collect(),
            ),
            _ => None,
        };
        WasOn {
            now,
            now_from: work.flows.last().map(|on| on.at),
            named_from: work.flows.iter().find(|on| on.version.is_some()).map(|on| on.at),
            earlier,
        }
    }

    /// The line of the cell of this id, as the records name it, as the version the work was on at this place had it:
    /// what a round that began there ran as.
    pub fn cell(&self, id: &CellId, at: Seq) -> RoundLine {
        match self.definition(id, at) {
            Ok((cell, outline)) => RoundLine::in_outline(cell, outline),
            Err(line) => line,
        }
    }

    /// The proof written by this ending, by the block name the work's records now read it as.
    pub(crate) fn completion_proof(&self, id: &CellId, at: Seq) -> Option<BlockId> {
        // default: without the recorded definition there is no usable proof, so release leaves the checkout in place.
        let Ok((cell, outline)) = self.definition(id, at) else {
            return None;
        };
        let now = self.now?;
        let proof = cell
            .completion_proof
            .as_ref()
            .filter(|_| cell.completes && cell.ends == Some(true))?;
        Some(flow::reading(now, outline.earlier_ids.len()).block(proof))
    }

    fn definition(&self, id: &CellId, at: Seq) -> Result<(&'a OutlinedCell, &'a Outline), RoundLine> {
        let now = self.now.ok_or(RoundLine::BeforeVersions)?;
        if self.named_from.is_some_and(|from| at <= from) {
            return Err(RoundLine::BeforeVersions);
        }
        let (placed, outline) = if self.now_from.is_none_or(|from| from < at) {
            (now.cell(id), now)
        } else {
            let earlier = self.earlier.as_ref().ok_or(RoundLine::Unreadable)?;
            let latest = earlier
                .partition_point(|past| past.from < at)
                .checked_sub(1)
                .ok_or(RoundLine::Unreadable)?;
            let past = &earlier[latest];
            (past.cells.get(id).copied(), past.outline)
        };
        placed.map(|cell| (cell, outline)).ok_or(RoundLine::Unreadable)
    }
}

/// The outline of each version kept that the work was on before the one it is on, in the order it was on them.
pub(crate) fn passed(work: &Work, outlines: &Outlines) -> Vec<Arc<Outline>> {
    let before = work.flows.len().saturating_sub(1);
    (work.flows[..before].iter())
        .filter_map(|on| on.version.as_ref().and_then(|version| outlines.get(version).cloned()))
        .collect()
}

/// The outline of the version a work was put on, or the fault of a work on a version the store does not keep.
pub(crate) fn outline_of(outlines: &Outlines, work: WorkNumber, version: &str) -> Result<Arc<Outline>, crate::Fault> {
    (outlines.get(version).cloned()).ok_or_else(|| crate::Fault::NoSuchVersion {
        work,
        version: version.to_string(),
    })
}

/// Reads what the work recorded through each of its moves in turn, as the outlines of the versions before and after
/// each say: a move from no version kept reads every name as it was recorded.
pub(crate) fn read(work: &mut Work, number: WorkNumber, outlines: &Outlines) -> Result<(), crate::Fault> {
    let moves = work.flows.clone();
    for pair in moves.windows(2) {
        let (Some(from), Some(to)) = (&pair[0].version, &pair[1].version) else {
            continue;
        };
        let (to, from) = (outline_of(outlines, number, to)?, outline_of(outlines, number, from)?);
        work.read(pair[1].at, flow::reading(&to, from.earlier_ids.len()));
    }
    Ok(())
}

/// What the installed outline's table of earlier ids would misread of the kept version's cells; none where it reads
/// each as the cell it is now, or as one taken out.
pub(crate) fn misread(installed: &Outline, kept: &Outline) -> Option<Misread> {
    let held = kept.earlier_ids.len();
    if installed.earlier_ids.get(..held) != Some(&kept.earlier_ids[..]) {
        return Some(Misread::Rewritten);
    }
    let reading = flow::reading(installed, held);
    let mut read: BTreeMap<CellId, Vec<CellId>> = BTreeMap::new();
    for cell in &kept.cells {
        read.entry(reading.cell(&cell.id)).or_default().push(cell.id.clone());
    }
    if let Some((reads_as, cells)) = read.iter().find(|(_, cells)| cells.len() > 1) {
        return Some(Misread::TwoAsOne {
            cells: cells.clone(),
            reads_as: reads_as.clone(),
        });
    }
    let taken_out = |id: &CellId| id.as_str().contains('@');
    (read.into_iter())
        .find(|(now, _)| !taken_out(now) && installed.cell(now).is_none())
        .map(|(reads_as, cells)| Misread::Lost {
            cell: cells[0].clone(),
            reads_as,
        })
}

/// How a work on an earlier version has ended on it, as the walk reads an end: a cell the outline says ends a work
/// has a run that finished, an outline kept before it said so ending a work at its last cell; or its cancel stands
/// with no run open.
pub(crate) fn ended(outline: &Outline, records: &Records) -> Option<End> {
    decide::ended_with(&outline.ending(), &outline.completing(), records)
}

/// How a work on no version kept ended: merged outside the engine where that is recorded, cancelled where its cancel
/// stands, and merged otherwise, the only ends there are.
pub(crate) fn ended_unkept(records: &Records) -> End {
    match (records.cancelled(), records.merged_outside()) {
        (_, Some(_)) => End::MergedOutside,
        (Some(_), None) => End::Cancelled,
        (None, None) => End::Merged,
    }
}

/// Puts the work on the installed version at this time from the version it is on, by that version's outline, none
/// where it was on none kept: what it recorded before reads through the renumberings between the two. The caller
/// adds any outstanding owner messages before saving the move. A line that began with a different prompt or form on
/// the installed version begins a new session as the driver next follows the work's sessions, as for any other change
/// of them.
pub(crate) fn put_on(work: &mut Work, now: Taken, from: Option<&Outline>, to: &Installed) {
    // default: a work on no version kept has nothing to renumber, so the identity reading is the correct one
    // (documented).
    let reading = from.map_or_else(Reading::default, |outline| {
        flow::reading(&to.outline, outline.earlier_ids.len())
    });
    work.onto(now, Some(to.version.clone()), reading);
}

#[cfg(test)]
mod tests {
    //! What a work's rounds are read on by the versions it was on: the line `WasOn::cell` gives a cell at a place.

    use flow::outline::{Renumbering, taken_out};
    use work::OnFlow;

    use super::*;

    /// An outline of these cells, each with the line it runs on (an engine's act on none), and this table of earlier
    /// ids.
    fn outline(cells: &[(&str, Option<&str>)], earlier_ids: Vec<Renumbering>) -> Outline {
        let mut outline = Outline::of(&repo_flows::deliver());
        let template = outline.cells[0].clone();
        outline.cells = (cells.iter())
            .map(|(id, line)| OutlinedCell {
                id: CellId::from(*id),
                line: line.map(str::to_string),
                ..template.clone()
            })
            .collect();
        outline.earlier_ids = earlier_ids;
        outline
    }

    /// A work put on these versions, each from its place; a version of none names no version.
    fn work_on(entries: &[(u64, Option<&str>)]) -> Work {
        Work {
            flows: (entries.iter())
                .map(|(at, version)| OnFlow {
                    at: Seq(*at),
                    version: version.map(str::to_string),
                })
                .collect(),
            ..Work::default()
        }
    }

    #[test]
    fn a_fork_of_a_message_task_reads_the_cells_restriction_on_the_old_outline() {
        let mut old = outline(&[("T4", Some("tester")), ("T5", Some("tester"))], Vec::new());
        old.lines = vec![flow::outline::OutlinedLine {
            name: "tester".to_string(),
            reads_only: Some(false),
            anew_at_limit: false,
        }];
        let mut kept = old.clone();
        kept.cells[1] = toml::from_str(
            r#"
            id = "T5"
            title = "Handle outstanding messages"
            line = "tester"
            agent = true
            messages_only = true
        "#,
        )
        .expect("the task as kept in its flow");

        assert_eq!(RoundLine::in_outline(&kept.cells[1], &kept).reads_only(), Some(true));
        assert_eq!(RoundLine::in_outline(&kept.cells[0], &kept).reads_only(), Some(false));
        assert_eq!(RoundLine::in_outline(&old.cells[1], &old).reads_only(), Some(false));
    }

    fn line(of: &str) -> RoundLine {
        RoundLine::of(Some(of.to_string()))
    }

    // A round that began before the first version the work was put on, or at its place, ran on none: the work was kept
    // before versions were, or put on one only then. Fails where such a round is read on the version the work is on now,
    // or as unreadable, which holds the work at fault.
    #[test]
    fn a_round_that_began_before_the_first_version_the_work_was_put_on_is_read_on_none() {
        let now = outline(&[("a", Some("main"))], Vec::new());
        let work = work_on(&[(2, None), (5, Some("v1"))]);
        let was = WasOn::of(&work, Some(&now), &[]);
        let a = CellId::from("a");
        assert_eq!(was.cell(&a, Seq(1)), RoundLine::BeforeVersions, "before every entry");
        assert_eq!(
            was.cell(&a, Seq(3)),
            RoundLine::BeforeVersions,
            "after the entry that names none"
        );
        assert_eq!(
            was.cell(&a, Seq(5)),
            RoundLine::BeforeVersions,
            "at the place of the first version"
        );
        assert_eq!(was.cell(&a, Seq(6)), line("main"), "after it, on the version it names");
        let kept_before = work_on(&[(2, None)]);
        let none = WasOn::of(&kept_before, None, &[]);
        assert_eq!(
            none.cell(&a, Seq(9)),
            RoundLine::BeforeVersions,
            "a work on no version kept"
        );
    }

    // A round whose version cannot say its cell is unreadable, which is the engine's defect and holds its work at
    // fault: the outlines passed are not one for each earlier entry that names a version, the version the round began on
    // has no cell of that id, or the version the work is on has none. An engine's act is no such case. Fails where any is
    // read on a line or on none, which would pass the defect for a state of the history.
    #[test]
    fn a_round_whose_version_cannot_say_its_cell_is_unreadable_and_an_engines_act_is_not() {
        let now = outline(&[("a", Some("main")), ("m", None)], Vec::new());
        let work = work_on(&[(1, Some("v1")), (5, Some("v2"))]);
        let (a, ghost, m) = (CellId::from("a"), CellId::from("ghost"), CellId::from("m"));
        let without = [Arc::new(outline(&[("b", Some("old"))], Vec::new()))];
        let lacking = WasOn::of(&work, Some(&now), &without);
        assert_eq!(
            lacking.cell(&a, Seq(3)),
            RoundLine::Unreadable,
            "the earlier version has no such cell"
        );
        let mismatch = WasOn::of(&work, Some(&now), &[]);
        assert_eq!(
            mismatch.cell(&a, Seq(3)),
            RoundLine::Unreadable,
            "no outline passed for the earlier entry"
        );
        assert_eq!(
            mismatch.cell(&a, Seq(6)),
            line("main"),
            "what began on the version it is on is read by it"
        );
        assert_eq!(
            mismatch.cell(&ghost, Seq(6)),
            RoundLine::Unreadable,
            "the version it is on has no such cell"
        );
        assert_eq!(
            mismatch.cell(&m, Seq(6)),
            RoundLine::Engine,
            "an engine's act has no line"
        );
    }

    // A cell renumbered or taken out since a round began is read as the version the round began on had it: by the id it
    // reads as now, or `taken_out` gives it. Fails where an earlier version's cells are keyed by the ids it had, which
    // finds neither.
    #[test]
    fn a_renumbered_and_a_taken_out_cell_are_read_on_the_line_of_the_version_the_round_began_on() {
        let earlier = outline(&[("old_a", Some("x")), ("gone", Some("y"))], Vec::new());
        let renumbering = Renumbering {
            ids: [(CellId::from("old_a"), CellId::from("a"))].into(),
            taken_out: vec![CellId::from("gone")],
        };
        let now = outline(&[("a", Some("main"))], vec![renumbering]);
        let work = work_on(&[(1, Some("v1")), (5, Some("v2"))]);
        let passed = [Arc::new(earlier)];
        let was = WasOn::of(&work, Some(&now), &passed);
        let gone = taken_out(&CellId::from("gone"), 1);
        assert_eq!(was.cell(&CellId::from("a"), Seq(3)), line("x"), "renumbered");
        assert_eq!(was.cell(&gone, Seq(3)), line("y"), "taken out");
        assert_eq!(was.cell(&CellId::from("a"), Seq(6)), line("main"), "after the move");
    }
}
