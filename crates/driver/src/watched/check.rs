//! The current status of a particular owner wait delivered to an architect.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use decide::records::WaitDisposition;
use decide::{
    BlockId, CellId, Condition, Decision, Flow, HaltId, Holder, Maker, Outsider, Room, Seq, TestKind, Waited,
};
use flow::Outline;
use store::{ItemNumber, WorkNumber};

use super::{WaitKey, first_words, named_waits};
use crate::{AtOnce, Driver, Held, Kept, On, owner};

/// Bounds the historical condition checks for one delivered wait.
const WRITE_CHECK_STEPS: usize = 32;

/// A delivered wait's status and the live reading of its work, where available.
pub struct CheckedOwnerWait {
    pub status: OwnerWaitStatus,
    pub delivered: bool,
    pub current: Option<(WorkNumber, Decision, Option<Holder>)>,
}

pub enum OwnerWaitStatus {
    Waiting(String),
    Gone(WaitDisposition),
    Withdrawn(WaitDisposition),
    Unrecognized,
    Undetermined(UncheckedWait),
}

pub enum UncheckedWait {
    NoState,
    NoHistory,
    EarlierFlow,
    WriteOrigin,
    WriteCheckLimit,
    NoEvidence,
}

impl Driver {
    /// Checks one delivered reference. The request shares what holds all works across its views.
    pub fn check_owner_wait(
        &self,
        work: WorkNumber,
        halt: Option<HaltId>,
        reference: &str,
        shared: &OnceCell<AtOnce>,
    ) -> CheckedOwnerWait {
        let unrecognized = || CheckedOwnerWait {
            status: OwnerWaitStatus::Unrecognized,
            delivered: false,
            current: None,
        };
        let named = self.wait_named(work, halt, reference);
        let delivered = named.is_some();
        let (asking, item, key) = match named {
            Some(named) => named,
            None => {
                let Some(own) = owner::OwnerPauseRef::read(reference) else {
                    return unrecognized();
                };
                let Some(asking) = self.works.get(&work).filter(|held| held.on.stands_at_root()) else {
                    return unrecognized();
                };
                let made_here = self.held_of(own.item).is_some_and(|source| {
                    asking.item.project == source.item.project
                        && decide::owner_wait_at(&source.work.records, own.pause).is_some()
                        && asking.item.project.as_deref().is_some_and(|project| {
                            source
                                .work
                                .acted_for(own.pause)
                                .is_some_and(|acted| acted.by.is_architect_of(project))
                        })
                });
                if !made_here {
                    return unrecognized();
                }
                (asking, own.item, WaitKey::Decides(own.pause))
            }
        };
        let unavailable = || CheckedOwnerWait {
            status: OwnerWaitStatus::Undetermined(UncheckedWait::NoState),
            delivered,
            current: None,
        };
        let Some(source) = self.held_of(item) else {
            return unavailable();
        };
        if source.item.project != asking.item.project {
            return unrecognized();
        }
        let number = source.head.number;
        let Some(kept) = self.work(number) else {
            return unavailable();
        };
        let at_once = shared.get_or_init(|| self.at_once());
        let (decision, holder) = match kept.on.end() {
            Some(end) => (Decision::Ended(end), None),
            None if kept.on.installed() => {
                let room = self.room_at(number, at_once);
                let decision =
                    self.shown_decision(number, decide::decide_in(&kept.flow.flow, &kept.work.records, room));
                let holder = engine::held::held_for_decision(kept.flow, kept.work, room, &decision);
                (decision, holder)
            }
            None => return unavailable(),
        };
        let status = status(source, &decision, holder, at_once.shared(), key, reference);
        CheckedOwnerWait {
            status,
            delivered,
            current: Some((number, decision, holder)),
        }
    }

    fn wait_named(
        &self,
        work: WorkNumber,
        halt: Option<HaltId>,
        reference: &str,
    ) -> Option<(&crate::Held, ItemNumber, WaitKey)> {
        let (item, key) = reference.split_once('/')?;
        let item = ItemNumber::from_written(item)?;
        let key = WaitKey::read(key)?;
        let run = self.wait_call_run(work, halt?)?;
        let (asking, block, from, through) = self.wait_slice(work, run)?;
        Self::entry_texts(asking, &block, from, through)
            .any(|text| text.lines().next() == Some(reference))
            .then_some((asking, item, key))
    }
}

impl WaitKey {
    fn read(text: &str) -> Option<Self> {
        let (kind, value) = text.split_once('/')?;
        // default: a malformed record place is an unrecognized reference, as is a key with no kind.
        let seq = |value: &str| value.parse().ok().map(Seq);
        match kind {
            "question" => Some(Self::Question(seq(value)?)),
            // default: a malformed message number is an unrecognized reference.
            "item-question" => Some(Self::ItemQuestion(value.parse().ok()?)),
            "pause" => Some(Self::Paused(seq(value)?)),
            "decide" => Some(Self::Decides(seq(value)?)),
            // default: a malformed halt number is an unrecognized reference.
            "run-limit" => Some(Self::RunLimit(HaltId(value.parse().ok()?))),
            "exchange" => {
                let (sender, rest) = value.split_once('/')?;
                let (recipient, version) = rest.split_once('/')?;
                Some(Self::Exchange(decide::ExchangeWait {
                    pair: decide::Exchange {
                        sender: sender.into(),
                        recipient: recipient.into(),
                    },
                    version: seq(version)?,
                }))
            }
            "cell-limit" => {
                let (cell, count) = value.split_once('/')?;
                // default: a malformed release count is an unrecognized reference.
                Some(Self::CellLimit(cell.into(), count.parse().ok()?))
            }
            "write" => match value.split_once('/') {
                Some((block, at)) => Some(Self::Write(block.into(), Some(seq(at)?))),
                None => Some(Self::Write(value.into(), None)),
            },
            _ => None,
        }
    }

    /// A reference may use the name the flow had when it was delivered. Accept a changed name where every
    /// outline that used it identifies the same cell or block today.
    pub(super) fn on(self, held: &Held) -> Option<Self> {
        match self {
            Self::CellLimit(cell, count) => Some(Self::CellLimit(held.wait_names.cell(&held.on, cell)?, count)),
            Self::Write(block, at) => Some(Self::Write(held.wait_names.block(&held.on, block)?, at)),
            key => Some(key),
        }
    }
}

/// The identities of names that could occur in a delivered reference. Built as the work is held or moved.
#[derive(Clone)]
pub(crate) enum WaitNames {
    Current,
    Earlier(Arc<EarlierNames>),
    Unknown,
}

#[derive(Default)]
pub(crate) struct EarlierNames {
    cells: BTreeMap<CellId, Option<CellId>>,
    blocks: BTreeMap<BlockId, Option<BlockId>>,
}

impl WaitNames {
    pub(crate) fn of(on: &On, passed: &[Arc<Outline>], work: &work::Work) -> Self {
        let Some(now) = on.outline() else {
            return Self::Unknown;
        };
        let before = work.flows.len().saturating_sub(1);
        let moves = work.flows[..before].iter().filter(|on| on.version.is_some());
        if moves.clone().count() != passed.len() {
            return Self::Unknown;
        }
        if passed.is_empty() {
            return Self::Current;
        }
        let mut names = EarlierNames::default();
        let mut reading = decide::Reading::default();
        let mut reads = work.readings.iter().rev().peekable();
        names.add(now, &reading);
        // Each move's existing reading is composed once, from the installed version back to the first kept one.
        for (outline, on) in passed.iter().rev().zip(moves.rev()) {
            while let Some(read) = reads.next_if(|read| read.at > on.at) {
                compose(&mut reading.cells, &read.reading.cells);
                compose(&mut reading.blocks, &read.reading.blocks);
            }
            names.add(outline, &reading);
        }
        Self::Earlier(Arc::new(names))
    }

    fn cell(&self, on: &On, cell: CellId) -> Option<CellId> {
        match self {
            Self::Current => on.outline()?.cell(&cell).map(|_| cell),
            Self::Earlier(names) => names.cells.get(&cell)?.clone(),
            Self::Unknown => None,
        }
    }

    fn block(&self, on: &On, block: BlockId) -> Option<BlockId> {
        match self {
            Self::Current => on.outline()?.from.contains_key(&block).then_some(block),
            Self::Earlier(names) => names.blocks.get(&block)?.clone(),
            Self::Unknown => None,
        }
    }
}

impl EarlierNames {
    fn add(&mut self, outline: &Outline, reading: &decide::Reading) {
        for cell in &outline.cells {
            remember(&mut self.cells, &cell.id, reading.cell(&cell.id));
        }
        for block in outline.from.keys() {
            remember(&mut self.blocks, block, reading.block(block));
        }
    }
}

fn compose<T: Clone + Ord>(later: &mut BTreeMap<T, T>, earlier: &BTreeMap<T, T>) {
    let renamed: Vec<_> = earlier
        .iter()
        // default: a name absent from the later reading keeps the name the earlier reading gave it.
        .map(|(was, next)| (was.clone(), later.get(next).unwrap_or(next).clone()))
        .collect();
    later.extend(renamed);
}

fn remember<T: Clone + Ord>(names: &mut BTreeMap<T, Option<T>>, name: &T, current: T) {
    names
        .entry(name.clone())
        .and_modify(|known| {
            if known.as_ref() != Some(&current) {
                *known = None;
            }
        })
        .or_insert(Some(current));
}

pub(super) fn status(
    held: &Held,
    decision: &Decision,
    holder: Option<Holder>,
    shared: owner::Shared<'_>,
    key: WaitKey,
    reference: &str,
) -> OwnerWaitStatus {
    let kept = held.kept();
    let proof = || WaitDisposition {
        work: kept.head.number.0,
        reference: reference.to_owned(),
    };
    if let WaitKey::Decides(at) = key
        && decide::owner_wait_was_withdrawn(&kept.work.records, at)
    {
        return OwnerWaitStatus::Withdrawn(proof());
    }
    if matches!(decision, Decision::Fault(_)) {
        return OwnerWaitStatus::Undetermined(UncheckedWait::NoState);
    }
    if let Decision::Ended(end) = decision {
        // An engine pause can be delivered after the work has ended, for a failure while releasing it.
        let after_end = match key {
            WaitKey::Paused(at) => decide::ended_at(*end, &kept.work.records).is_none_or(|ended| at >= ended),
            WaitKey::ItemQuestion(_) => true,
            _ => false,
        };
        if !after_end {
            return OwnerWaitStatus::Gone(proof());
        }
    }
    let Some(key) = key.on(held) else {
        return OwnerWaitStatus::Undetermined(UncheckedWait::EarlierFlow);
    };
    match cleared(kept, &key) {
        Ok(true) => return OwnerWaitStatus::Gone(proof()),
        Err(reason) => return OwnerWaitStatus::Undetermined(reason),
        Ok(false) => {}
    }
    if let Some((_, wait)) = named_waits(kept, decision, holder, shared).find(|(live, _)| {
        live == &key
            || matches!((&key, live), (WaitKey::CellLimit(cell, from), WaitKey::CellLimit(current, count))
            if cell == current && count >= from)
    }) {
        return OwnerWaitStatus::Waiting(first_words(&wait.why));
    }
    OwnerWaitStatus::Undetermined(UncheckedWait::NoEvidence)
}

fn cleared(kept: Kept<'_>, key: &WaitKey) -> Result<bool, UncheckedWait> {
    let records = &kept.work.records;
    Ok(match key {
        WaitKey::Paused(at) => records.resumed_at().is_some_and(|resumed| resumed > *at),
        WaitKey::Decides(at) => decide::owner_wait_ended(records, *at),
        WaitKey::RunLimit(halt) => records.halted_of(*halt).is_some_and(|entry| {
            records.done_at(*halt).is_some() || records.run_finished(entry.run) || records.run_abandoned(entry.run)
        }),
        WaitKey::Exchange(wait) => records
            .exchange_releases
            .back()
            .take_while(|r| r.at > wait.version)
            .any(|r| r.wait == *wait),
        WaitKey::CellLimit(cell, count) => records.let_go.get(*count).is_some_and(|first| {
            records
                .last_cell_release(cell)
                .is_some_and(|released| released >= first.at)
        }),
        WaitKey::Question(at) => {
            let original = records.questions.get(records.questions.partition_point(|q| q.at < *at));
            original
                .filter(|q| q.at == *at)
                .and_then(|q| decide::questions::question(records, &q.name, None))
                .is_some_and(|standing| standing.latest.at > *at || standing.answer.is_some())
        }
        WaitKey::ItemQuestion(message) => {
            let Some(question) = work::talk::question(kept.work, *message) else {
                return Err(UncheckedWait::NoEvidence);
            };
            work::talk::answer(kept.work, *message, question.version).is_some()
        }
        WaitKey::Write(block, previous) => {
            let next = records.next_block_version(block, *previous);
            let latest = records.last_person_write(block).filter(|&at| Some(at) > *previous);
            if next.is_some() && latest.is_none() {
                return Err(UncheckedWait::NoEvidence);
            }
            // The original version stood until the first write, even where that write supplied no new input.
            let origin = write_origin(kept, block, *previous, next)?;
            let writes = match origin.1 {
                None => [records.next_meaning_candidate(block, *previous), None, None],
                Some(condition) => match required_value(&kept.flow.flow, condition) {
                    Some(value) => {
                        if matches!(condition, Condition::Test(name) if {
                            let test = &kept.flow.flow.tests()[name];
                            test.kind == TestKind::All && test.reads.len() > 1
                        }) {
                            return all_values_cleared(kept, block, *previous, value, origin.0, condition);
                        }
                        let Some((first, last)) = records.person_value_change_bounds(block, value, *previous) else {
                            return Ok(false);
                        };
                        [Some(first), Some(last), None]
                    }
                    None => {
                        let changed = next.and_then(|at| records.next_meaning_candidate(block, Some(at)));
                        [next, changed, latest]
                    }
                },
            };
            let mut checked = None;
            for at in writes.into_iter().flatten() {
                if checked == Some(at)
                    || !records
                        .written_at(block, at)
                        .is_some_and(|write| write.by == Outsider::Person)
                {
                    continue;
                }
                if write_cleared(kept, block, at, origin)? {
                    return Ok(true);
                }
                checked = Some(at);
            }
            return Ok(false);
        }
    })
}

/// Finds a person's write where all of a test's blocks have the required value. While another block is missing the
/// value, no approval of this block can clear the wait. Jump to the next place where every missing block could hold.
fn all_values_cleared(
    kept: Kept<'_>,
    block: &BlockId,
    mut after: Option<Seq>,
    value: &str,
    cell: &CellId,
    condition: &Condition,
) -> Result<bool, UncheckedWait> {
    let records = &kept.work.records;
    let flow = &kept.flow.flow;
    let Some((_, latest)) = records.person_value_change_bounds(block, value, after) else {
        return Ok(false);
    };
    if write_cleared(kept, block, latest, (cell, Some(condition)))? {
        return Ok(true);
    }
    for _ in 1..WRITE_CHECK_STEPS {
        let Some(at) = records.next_person_value_change(block, value, after) else {
            return Ok(false);
        };
        if at >= latest {
            return Ok(false);
        }
        let missing = decide::keeping_indexed_before(flow, records, cell, condition, Seq(at.0 + 1))
            .ok_or(UncheckedWait::NoHistory)?;
        if missing.is_empty() && write_cleared(kept, block, at, (cell, Some(condition)))? {
            return Ok(true);
        }
        let mut next = at;
        for input in missing {
            let Some(changed) = records.next_value_change(&input, value, at) else {
                return Ok(false);
            };
            next = next.max(changed);
        }
        after = Some(next);
    }
    // The latest candidate was checked before the loop. This lookup only asks whether an earlier one remains.
    if records
        .next_person_value_change(block, value, after)
        .is_some_and(|at| at < latest)
    {
        Err(UncheckedWait::WriteCheckLimit)
    } else {
        Ok(false)
    }
}

/// The value a write must supply for a positive value condition. Other tests can hold without a particular value.
fn required_value<'a>(flow: &'a Flow, condition: &'a Condition) -> Option<&'a str> {
    match condition {
        Condition::Is { value, .. } => Some(value),
        Condition::Test(name) => {
            let test = &flow.tests()[name];
            match test.kind {
                TestKind::All | TestKind::Any => test.is.as_deref(),
                _ => None,
            }
        }
    }
}

/// A write reference names a block and its version. Prove its origin only where those could name one wait.
fn write_origin<'a>(
    kept: Kept<'a>,
    block: &BlockId,
    previous: Option<Seq>,
    before: Option<Seq>,
) -> Result<(&'a CellId, Option<&'a Condition>), UncheckedWait> {
    if kept
        .work
        .version()
        .is_some_and(|on| on.at > Seq(0) && previous < Some(on.at))
    {
        return Err(UncheckedWait::EarlierFlow);
    }
    let flow = &kept.flow.flow;
    let records = &kept.work.records;
    let keeping = |cell, condition| match before {
        Some(at) => decide::keeping_indexed_before(flow, records, cell, condition, at).ok_or(UncheckedWait::NoHistory),
        None => Ok(decide::keeping(flow, records, cell, condition)),
    };
    let reads = |key: &Condition| match key {
        Condition::Is { block: named, .. } => named == block,
        Condition::Test(name) => {
            let test = &flow.tests()[name];
            test.reads.contains(block) || test.answer.as_ref().is_some_and(|answer| answer.questions == *block)
        }
    };
    // A condition of unchanged versions holds or fails throughout the life of the reference's version. A test of
    // an answer or a standing value also depends on questions or on which cells apply.
    let can_read_throughout = |key: &Condition| {
        let blocks = match key {
            Condition::Is { block, .. } => std::slice::from_ref(block),
            Condition::Test(name) => {
                let test = &flow.tests()[name];
                if matches!(test.kind, TestKind::Answered | TestKind::NoneStanding) {
                    return false;
                }
                &test.reads
            }
        };
        blocks.iter().all(|input| {
            records
                .next_block_version(input, previous)
                .is_none_or(|at| before.is_some_and(|end| at >= end))
        })
    };
    let mut origin = None;
    'cells: for cell in flow.cells() {
        let mut always_applies = true;
        for condition in &cell.applies {
            if !can_read_throughout(condition) {
                always_applies = false;
            } else if !keeping(&cell.id, condition)?.is_empty() {
                continue 'cells;
            }
        }
        let mut holds_here = false;
        for condition in cell.requires.iter().filter(|key| reads(key)) {
            if can_read_throughout(condition) {
                if !keeping(&cell.id, condition)?.contains(block) {
                    continue;
                }
                holds_here = always_applies;
            }
            if origin.replace((&cell.id, Some(condition))).is_some() {
                return Err(UncheckedWait::WriteOrigin);
            }
        }
        // A gate that always applies and stays false for this owner's block stops the walk from reaching later cells.
        if holds_here {
            return origin.ok_or(UncheckedWait::WriteOrigin);
        }
    }
    if let Some(last) = flow.cells().last().filter(|cell| cell.runs_on.contains(block))
        && origin.replace((&last.id, None)).is_some()
    {
        return Err(UncheckedWait::WriteOrigin);
    }
    origin.ok_or(UncheckedWait::WriteOrigin)
}

/// Check the owner's write against the cell and condition that held the original wait.
fn write_cleared(
    kept: Kept<'_>,
    block: &BlockId,
    at: Seq,
    (cell, condition): (&CellId, Option<&Condition>),
) -> Result<bool, UncheckedWait> {
    let records = &kept.work.records;
    let flow = &kept.flow.flow;
    if kept.work.flows.last().is_some_and(|on| at <= on.at) {
        return Err(UncheckedWait::EarlierFlow);
    }
    let decision = |at| decide::decide_indexed_before(flow, records, Room::FREE, at).ok_or(UncheckedWait::NoHistory);
    let before = decision(at)?;
    let Decision::Wait { at: waiting, on } = &before else {
        return Ok(false);
    };
    if waiting != cell {
        return Ok(false);
    }
    if let Some(condition) = condition {
        let keeping =
            |at| decide::keeping_indexed_before(flow, records, cell, condition, at).ok_or(UncheckedWait::NoHistory);
        return Ok(on.iter().any(
            |wait| matches!(wait, Waited::Precondition { on, by } if on == condition && by.contains(&Maker::Owner)),
        ) && keeping(at)?.contains(block)
            && keeping(Seq(at.0 + 1))?.is_empty());
    }
    if !on
        .iter()
        .any(|wait| matches!(wait, Waited::New { block: named, by } if named == block && by.contains(&Maker::Owner)))
    {
        return Ok(false);
    }
    decide::input_is_new_indexed_at(flow, records, cell, block, at).ok_or(UncheckedWait::NoHistory)
}
