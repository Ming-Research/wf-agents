//! The recorded merge check relevant to a message. Reading it does not reserve the merge turn.

use decide::flow::Condition;
use decide::{BlockId, Decision, Room, RunId, Seq};
use flow::{Block, Compiled};
use work::{LotOutcome, Unreadable, Work};

/// The source that writes the works checked together.
pub const LOT: &str = "lot";

pub fn lot_block(flow: &Compiled) -> Option<(&BlockId, &Block)> {
    flow.blocks
        .iter()
        .find(|(_, block)| block.writers.outside.as_deref() == Some(LOT))
}

/// The most recent run of a check that takes the turn, with its abandoned and finished flags.
pub fn latest_run(flow: &Compiled, work: &Work, before: Option<Seq>) -> Option<(RunId, bool, bool)> {
    let cells = flow
        .flow
        .cells()
        .iter()
        .filter(|cell| decide::checks_a_lot(&flow.flow, &cell.id));
    work.records.latest_run_of_before(cells.map(|cell| &cell.id), before)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    Passed,
}

/// The check the work is running or whose candidate is awaiting merge now.
pub fn current(flow: &Compiled, work: &Work, decision: &Decision) -> Result<Option<Status>, Unreadable> {
    if crate::spoken::receiving(flow, work).is_err() || decide::paused(&work.records) {
        return Ok(None);
    }
    let Some(check) = Check::read(flow, work, None)? else {
        return Ok(None);
    };
    if check.running(decision) {
        return Ok(Some(Status::Running));
    }
    Ok((approaching_merge(flow, decision) && check.passed(flow, work, None)?).then_some(Status::Passed))
}

/// Whether the walk goes on to the merge: what it does next is the merge, or the look before it.
fn approaching_merge(flow: &Compiled, decision: &Decision) -> bool {
    let next = match decision {
        Decision::Run { cell, .. } | Decision::GoOn { cell, .. } | Decision::Busy { cell, .. } => cell,
        Decision::Wait { at, .. } => at,
        _ => return false,
    };
    let next = flow.flow.place(next).map(|index| &flow.cells[index]);
    next.is_some_and(|cell| matches!(cell.act.as_deref(), Some("landable" | "merge")))
}

/// The check displaced by an accepted request, as it was when sent or as it stood before the editor began.
pub(crate) fn before_edit(
    flow: &Compiled,
    work: &Work,
    sent: Seq,
    delivery: Seq,
) -> Result<Option<Status>, Unreadable> {
    let Some(sending) = Check::read(flow, work, Some(sent))? else {
        return Ok(None);
    };
    let Some(decision) = decide::decide_indexed_before(&flow.flow, &work.records, Room::FREE, sent) else {
        return Ok(None);
    };
    let was_running = sending.running(&decision);
    // A pass the work has already left, as for an earlier request, is not what this one finds.
    if !was_running && !(approaching_merge(flow, &decision) && sending.passed(flow, work, Some(sent))?) {
        return Ok(None);
    }
    let delivered = Check::read(flow, work, Some(delivery))?;
    if let Some(delivered) = delivered
        && delivered.run == sending.run
        && delivered.list == sending.list
        && delivered.passed(flow, work, Some(delivery))?
    {
        return Ok(Some(Status::Passed));
    }
    Ok(was_running.then_some(Status::Running))
}

struct Check {
    run: RunId,
    list: Seq,
    finished: bool,
}

impl Check {
    fn read(flow: &Compiled, work: &Work, before: Option<Seq>) -> Result<Option<Self>, Unreadable> {
        let Some((block, _)) = lot_block(flow) else {
            return Ok(None);
        };
        let records = &work.records;
        let Some(list) = decide::latest_version(records, block, before) else {
            return Ok(None);
        };
        let Some((run, false, finished)) = latest_run(flow, work, before) else {
            return Ok(None);
        };
        if records.run_told_before(run, block, before) != Some(list) || work.content(block, list)?.is_none() {
            return Ok(None);
        }
        Ok(Some(Self { run, list, finished }))
    }

    fn running(&self, decision: &Decision) -> bool {
        !self.finished && matches!(decision, Decision::Busy { run, .. } if *run == self.run)
    }

    fn passed(&self, flow: &Compiled, work: &Work, before: Option<Seq>) -> Result<bool, Unreadable> {
        if !self.finished {
            return Ok(false);
        }
        let records = &work.records;
        let finish = records.finish_of(self.run).expect("the recorded run finished");
        let verdicts = &work.records.lot_checks;
        let Some(verdict) = verdicts
            .partition_point_held(|verdict| verdict.at < finish.at)
            .checked_sub(1)
            .and_then(|index| verdicts.get(index))
        else {
            return Ok(false);
        };
        let (lot, _) = lot_block(flow).expect("the recorded check has a lot block");
        if verdict.check.run != self.run
            || verdict.check.outcome != LotOutcome::Passed
            || records.run_told_before(self.run, lot, Some(verdict.at)) != Some(self.list)
        {
            return Ok(false);
        }
        // A verdict can be recorded before the act has successfully handed in the choice that allows merging.
        let gates = flow
            .cells
            .iter()
            .zip(flow.flow.cells())
            .filter(|(spec, _)| spec.act.as_deref() == Some("merge"));
        let accepted = gates.flat_map(|(_, cell)| &cell.requires).any(|condition| {
            matches!(condition, Condition::Is { block, value } if finish.writes.iter().any(|write|
                &write.block == block && write.value.as_ref() == Some(value))
                && decide::latest_version(records, block, before) == Some(finish.at))
        });
        if !accepted {
            return Ok(false);
        }
        // A passing candidate belongs to the recorded branch head and base the check read.
        for (block, declared) in &flow.blocks {
            if matches!(declared.writers.outside.as_deref(), Some("head" | "main"))
                && records.run_told_before(self.run, block, Some(finish.at))
                    != decide::latest_version(records, block, before)
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
