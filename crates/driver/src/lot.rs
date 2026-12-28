//! The lot of a project: the works checked and merged together, their commits made one on another and the full
//! workflows run on the last alone, and where it fails on the last of the works before the first failing one, which may
//! then merge without the others, as the project's declaration lets as many as `lot_most` be (decision
//! a-project-checks-and-merges-a-lot-at-a-time, and decision a-lot-is-a-datum-the-engine-writes). Which works make the
//! lot that has the project's turn is worked out by the driver alone, which sees every work, from how each stands as to
//! the turn ([`choose`]); the list is written into each work of the lot, in the block of the flow whose source is
//! [`LOT`], so that each work's records say which lot it was checked in, and a new list begins its check again
//! (`stops_acts`). The list is read back from what was written ([`list_of`]), by the words of the work's own flow,
//! which hold it once.

use decide::{BlockId, Decision, RunId, Seq, Waited};
use flow::Compiled;
use store::WorkNumber;
use work::{Time, Unreadable, Work};

use crate::turn::Stood;

/// The source of the block the driver writes as a work is given its project's turn with the works checked and merged
/// together with it, and again as that list changes: the works of the lot, in order.
pub const LOT: &str = "lot";

/// The place in the text of a block of [`LOT`] that the list fills.
pub const WORKS: &str = "works";

/// The block of the flow whose source is [`LOT`], with its definition, where the flow has one.
pub fn block_of(flow: &Compiled) -> Option<(&decide::BlockId, &flow::Block)> {
    (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(LOT))
}

/// The two parts of the text of the block around the place the list fills, where the text holds that place once.
fn around(declared: &flow::Block) -> Option<(&str, &str)> {
    let text = declared.writes.get(crate::TEXT)?;
    let place = format!("{{{WORKS}}}");
    let (before, after) = text.split_once(&place)?;
    (!after.contains(&place)).then_some((before, after))
}

/// Whether the block of [`LOT`] can be read back as the driver writes it: no choice, written by no cell, its text
/// holding the place of the list once and its `between` something to split by.
pub fn readable(declared: &flow::Block) -> bool {
    declared.values.is_none()
        && declared.writers.cells.is_empty()
        && around(declared).is_some()
        && declared
            .writes
            .get(crate::BETWEEN)
            .is_some_and(|between| !between.is_empty())
}

/// What the block of [`LOT`] says of this list, in the words its definition gives: each work as the engine writes a
/// work's number, `between` between two.
pub fn content(declared: &flow::Block, list: &[WorkNumber]) -> String {
    let works: Vec<String> = list.iter().map(WorkNumber::to_string).collect();
    flow::agents::fill(
        declared.writes.must(crate::TEXT),
        &[(WORKS, &works.join(declared.writes.must(crate::BETWEEN)))],
    )
}

/// The list a text of the block says, read back as [`content`] wrote it; none where it is not so written.
pub fn read(declared: &flow::Block, content: &str) -> Option<Vec<WorkNumber>> {
    let (before, after) = around(declared)?;
    let between = declared.writes.get(crate::BETWEEN)?;
    let middle = content.strip_prefix(before)?.strip_suffix(after)?;
    (middle.split(between))
        // default: a part that is no work's number makes the text no list the driver wrote, which reads as none.
        .map(|work| work.strip_prefix('W')?.parse().ok().map(WorkNumber))
        .collect()
}

/// The works the latest version of the work's block of [`LOT`] lists, in order, with the place of that version: none
/// where its flow has no such block, or no version of it was written, or what was written does not read as a list.
pub fn listed(flow: &Compiled, work: &Work) -> Result<Option<(Vec<WorkNumber>, Seq)>, Unreadable> {
    let Some((block, declared)) = block_of(flow) else {
        return Ok(None);
    };
    let Some(latest) = decide::latest_version(&work.records, block, None) else {
        return Ok(None);
    };
    let content = work.content(block, latest)?;
    Ok(content.and_then(|content| Some((read(declared, &content)?, latest))))
}

/// The works the latest version of the work's block of [`LOT`] lists, in order ([`listed`]).
pub fn list_of(flow: &Compiled, work: &Work) -> Result<Option<Vec<WorkNumber>>, Unreadable> {
    Ok(listed(flow, work)?.map(|(list, _)| list))
}

/// The head this round adopted during preparation, once it fixed its check's base.
pub fn adopted_main(flow: &Compiled, work: &Work, run: RunId, round: usize) -> Option<String> {
    let (block, _) = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(crate::MAIN))?;
    let began = work.records.round_place(run, round)?;
    let puts = work.records.put_in_of(run);
    let adopted = puts
        .iter()
        .rev()
        .take_while(|put| put.at > began)
        .find(|put| put.adopted_main && &put.block == block)?;
    // default: an unreadable version cannot establish this check's base.
    let content = work.content(block, adopted.version).ok()??;
    crate::main_head(flow, &content)
}

/// The works the version of the work's block of [`LOT`] written at `at` lists; none where it does not read as a list.
fn list_at(declared: &flow::Block, block: &BlockId, work: &Work, at: Seq) -> Option<Vec<WorkNumber>> {
    // default: an earlier list that cannot be read is no list to compare with, so that the check is not taken as run
    // again on one version; the latest is read by [`listed`], which fails on it.
    read(declared, &work.content(block, at).ok()??)
}

/// The write that brings the work's block of [`LOT`] to list these works, where its latest version lists others or
/// none; none where it lists them already, or its flow has no such block.
pub fn written(flow: &Compiled, work: &Work, list: &[WorkNumber]) -> Option<engine::Event> {
    // A latest list that cannot be read is written anew.
    if list_of(flow, work).is_ok_and(|now| now.as_deref() == Some(list)) {
        return None;
    }
    write(flow, list)
}

/// The write of a version of the block of [`LOT`] that lists these works, whatever the work's latest version lists, as
/// where the lot is checked again ([`Checking`]); none where the flow has no such block.
pub fn write(flow: &Compiled, list: &[WorkNumber]) -> Option<engine::Event> {
    let (block, declared) = block_of(flow)?;
    Some(engine::Event::Wrote {
        block: block.clone(),
        by: decide::Outsider::Outside,
        content: content(declared, list),
        matters: true,
        value: None,
    })
}

/// How a work of a lot stands as to its check, the run of a cell of its flow that the list runs and that takes the turn
/// ([`decide::checks_a_lot`]): what the driver reads of each work of a lot before it gives a round of that check to one
/// of them, so that the works of a lot check together, once on each version of their list (decision
/// a-lot-is-a-datum-the-engine-writes). The rounds of a lot's check share what they come to, kept in memory by the list
/// (crate `carry`, module `acts::lot`): a round given while another work of the lot is past its check, or alongside a
/// round of the check before, would wait for what no round under way gives, or take what the check before came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Checking {
    pub check: Check,
    /// Whether a run of the check that began now would be on a version of the list that a run of its check already
    /// ended on: its latest run of the check was told the latest version and has ended, or, where a round of it is
    /// under way, ends as that round hands in.
    pub again: bool,
    /// Whether it is past its check on the latest version of the list and the work waits only for what the check's
    /// latest run said it waits for, a new version of a block a source outside the work writes that stops no act: as a
    /// check its lot's verdict held, what failed failing on main as well, waits for main. Such a work stays in its lot
    /// while another work of it holds the turn ([`choose`]).
    pub waits: bool,
}

/// Where a work's check stands ([`Checking`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Check {
    /// A round of it is under way.
    UnderWay,
    /// A round of it is under way and being stopped, given the list the work holds now in an earlier version of it.
    Stopping,
    /// It is to run: a run of it is to begin, or to go on where it rests, or the latest list is new to it. `begins`
    /// where the walk begins a round of it now, were the turn the work's.
    ToRun { begins: bool },
    /// It is past: none of the above, as where the work merges, waits to merge, or waits for main.
    Past,
}

impl Checking {
    /// Whether a work whose check stands so keeps another work of its lot from beginning a round of its check: as long
    /// as its round of the check before is being stopped, so that the rounds of both are under way together; and where
    /// it is past its check, until the list written anew checks it again with the other ([`Check`]). A round of the
    /// check under way keeps none: a work that would begin a run beside it either joins it, both being on the same
    /// version of the list, or would begin on a version its own check ended on, which keeps it whatever the others
    /// stand at ([`Checking::again`]). A work whose pause holds its check back keeps the other from the turn, at every
    /// cell that takes it, and not from its check alone (`Driver::held_back_in_lot`).
    pub fn keeps(&self) -> bool {
        match self.check {
            Check::Stopping | Check::Past => true,
            Check::UnderWay | Check::ToRun { .. } => false,
        }
    }
}

/// How the work stands as to its check ([`Checking`]), as the walk of its records with nothing held back decides
/// (`decision`): none where its flow has no block of [`LOT`], or no cell of its flow is a lot's check, or no list was
/// written into it.
pub(crate) fn checking(flow: &Compiled, work: &Work, decision: &Decision) -> Option<Checking> {
    let (block, declared) = block_of(flow)?;
    let of_check = |cell: &decide::CellId| decide::checks_a_lot(&flow.flow, cell);
    if !flow.flow.cells().iter().any(|cell| of_check(&cell.id)) {
        return None;
    }
    let r = &work.records;
    let latest = decide::latest_version(r, block, None)?;
    let checks = (flow.flow.cells().iter())
        .filter(|cell| of_check(&cell.id))
        .map(|cell| &cell.id);
    // The latest run of the check, with whether it was abandoned and whether it finished.
    let last = r.latest_run_of(checks);
    // The version of the list the run was told: the one it began from, or one put in to it later.
    let told = |run| r.run_told(run, block);
    let new = last.is_none_or(|(run, _, _)| told(run).is_none_or(|at| at < latest));
    let open = last.is_some_and(|(_, abandoned, finished)| !abandoned && !finished);
    let again = last.is_some() && !new && !open;
    if let Decision::Busy { cell, run } = decision
        && of_check(cell)
    {
        // A round under way of a run that has not finished is of a run that was abandoned where the run is not open. One
        // of a run told the latest version, which a walk that did not stop it says, ends that run on it as it hands in,
        // and the walk begins the next run, where one is to begin, in the step that takes the hand-in.
        if r.run_open(*run) {
            return Some(Checking {
                check: Check::UnderWay,
                again: !new,
                waits: false,
            });
        }
        let given = last
            .and_then(|(run, _, _)| told(run))
            .and_then(|at| list_at(declared, block, work, at));
        if given.is_some() && given == list_at(declared, block, work, latest) {
            return Some(Checking {
                check: Check::Stopping,
                again,
                waits: false,
            });
        }
    }
    let paused = decide::paused(r);
    let (runs, begins) = match decision {
        // A run the owner's words begin runs whatever the pause.
        Decision::Run { cell, .. } if of_check(cell) => (true, true),
        Decision::GoOn { cell, .. } if of_check(cell) => (true, !paused),
        Decision::Paused { cell } if of_check(cell) => (true, false),
        _ => (false, false),
    };
    let check = if new || open || runs {
        Check::ToRun { begins }
    } else {
        Check::Past
    };
    // The walk waits at whichever cell the check's output holds back, for what the check's latest run said it waits
    // for.
    let checked_by = last.map(|(run, _, _)| run);
    let waits = check == Check::Past
        && matches!(decision, Decision::Wait { on, .. } if !on.is_empty()
            && (on.iter()).all(|waited| matches!(waited,
                Waited::Outside { source, run, .. }
                    if Some(*run) == checked_by && !flow.flow.source_stops_acts(source))));
    Some(Checking { check, again, waits })
}

/// How a work stands as the choice of its project's lot reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stands {
    pub number: WorkNumber,
    /// How it stands as to the turn now: holding it, or wanting it and since when; none where neither.
    pub stood: Option<Stood>,
    /// The works its latest list names, where one was written into it.
    pub list: Option<Vec<WorkNumber>>,
    /// Whether its check left the lot of that list and waits for a list of its own, as one whose work does not merge
    /// onto the works before it does.
    pub anew: bool,
    /// Whether it ended merged.
    pub landed: bool,
    /// Whether it can be listed with other works: its flow has a block of the lot, and no merge request of it may be on
    /// main. One that cannot takes the turn alone, or stays with the list it has.
    pub listable: bool,
    /// Whether its check, past on its latest list, waits for main, as where its lot's verdict held it
    /// ([`Checking::waits`]).
    pub waits: bool,
    /// Whether its item is put first in the queue ([`store::Item::queue_first`]).
    pub put_first: bool,
    /// Since when main has kept it out for the time that makes it lead, where it leads ([`crate::merge_first`]).
    pub leads_since: Option<Time>,
}

/// A work that waits for the turn, as the order of the queue reads it ([`queue`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Waiting {
    pub number: WorkNumber,
    /// Since when it has wanted the turn.
    pub since: Time,
    pub put_first: bool,
    /// Since when it reached the count that makes it lead, where it leads.
    pub leads_since: Option<Time>,
}

/// Where a work stands in the order of the queue before the time it has wanted the turn: those put first by hand, then
/// those that lead, the one that reached the count first ahead, then the others.
fn rank(put_first: bool, leads_since: Option<Time>) -> (bool, bool, Option<Time>) {
    (!put_first, leads_since.is_none(), leads_since)
}

/// The order in which the works that wait for the turn are let in, which the choice of the lot ([`choose`]) and the
/// reading of whose turn it was ([`crate::turn::whose`]) share: those put first by hand, then those that lead
/// ([`crate::merge_first`]), then those that have wanted it longest, the lower number first where two began to want it
/// at one time.
pub(crate) fn queue(mut waiting: Vec<Waiting>) -> Vec<Waiting> {
    waiting.sort_by_key(|w| (rank(w.put_first, w.leads_since), w.since, w.number));
    waiting
}

impl Stands {
    fn holds(&self) -> bool {
        matches!(self.stood, Some(Stood::Holds { .. }))
    }

    /// Since when it has wanted the turn, where it wants it and its own pause does not pass it over.
    fn wanting(&self) -> Option<Time> {
        match self.stood {
            Some(Stood::Wants {
                since,
                passed_over: false,
            }) => Some(since),
            _ => None,
        }
    }
}

/// The lot that has the turn of a project whose works stand so, in the order their commits are made: none where no work
/// of it holds or wants the turn. The project lets as many as `most` works be in one lot.
///
/// Where works hold the turn, the lot is the list the first of them to hold it holds, a work with no list holding it
/// alone, while every work it names holds the turn, has ended merged, wants the turn to begin its check, as one the
/// list is being written into does, or, holding that list, waits for main past its check, as each work of a lot its
/// verdict held does once it has handed in while the others hand in theirs; and every work that holds the turn is named
/// in it. Otherwise, as where a work of it was sent back, paused, cancelled or left the lot, the list is made anew: the
/// works of it that stay, in its order, then any other work that holds the turn, then those waiting in the order of the
/// queue ([`queue`]), up to `most`; in the list so made the works put first come first, then those that lead, so that
/// their commits are made under the others' and can land though a work behind them fails. A work its own pause holds is
/// passed over; so is one that left a lot and waits for a list of its own while a work that lot named holds the turn,
/// so that it is put in no lot with the works it did not merge onto before they have landed or left. A work that cannot
/// be listed with others makes a lot of its own: none is put in a lot with it, and where it has waited longer than the
/// next work to be put in, the filling stops at it, so that it keeps its place and takes the turn alone next.
///
/// While a work the list names holds the turn with a merge request that may be on main, the list stands as it is: the
/// works before a failed lot's first failing one merge while others of it have not, and a list written meanwhile would
/// name works that merge and give no round of its check, which the others' rounds would wait for. A work that leaves
/// with a merge request of its own that may be on main, as one of a push with no answer that the engine then pauses, is
/// not such an other: the list is made anew without it, so that the merge of those left does not wait for it.
pub(crate) fn choose(works: &[Stands], most: usize) -> Option<Vec<WorkNumber>> {
    let of = |number: WorkNumber| works.iter().find(|w| w.number == number);
    let listable = |number: WorkNumber| of(number).is_none_or(|w| w.listable);
    let holds = |number: WorkNumber| of(number).is_some_and(Stands::holds);
    let mut holders: Vec<&Stands> = works.iter().filter(|w| w.holds()).collect();
    holders.sort_by_key(|w| match w.stood {
        Some(Stood::Holds { from }) => (from, w.number),
        _ => (Time(0), w.number),
    });
    let current: Vec<WorkNumber> = match holders.first() {
        // default: a work that holds the turn with no list written into it holds it alone, as one whose flow has no
        // block of the lot does.
        Some(first) => first.list.clone().unwrap_or_else(|| vec![first.number]),
        None => Vec::new(),
    };
    let stays = |number: WorkNumber| of(number).is_some_and(|w| w.holds() || (w.wanting().is_some() && !w.anew));
    let held = |number: WorkNumber| of(number).is_some_and(|w| w.waits && w.list.as_ref() == Some(&current));
    let standing = !current.is_empty()
        && (current.iter()).all(|n| stays(*n) || held(*n) || of(*n).is_some_and(|w| w.landed))
        && holders.iter().all(|w| current.contains(&w.number));
    // A work listed alone, as one whose flow has no block of the lot, is not listable either: nothing is added to it.
    let merging = (current.iter()).any(|n| of(*n).is_some_and(|w| w.holds() && !w.listable))
        // default: a work the choice reads nothing of has no merge request it could read as unanswered.
        && (current.iter()).all(|n| stays(*n) || held(*n) || of(*n).is_none_or(|w| w.landed || w.listable))
        && holders.iter().all(|w| current.contains(&w.number));
    if standing || merging {
        return Some(current);
    }
    let mut lot: Vec<WorkNumber> = current.iter().copied().filter(|n| stays(*n)).collect();
    for holder in &holders {
        if !lot.contains(&holder.number) {
            lot.push(holder.number);
        }
    }
    let waiting: Vec<Waiting> = (works.iter())
        .filter(|w| !lot.contains(&w.number))
        .filter(|w| !(w.anew && w.list.as_ref().is_some_and(|left| left.iter().any(|n| holds(*n)))))
        .filter_map(|w| {
            Some(Waiting {
                number: w.number,
                since: w.wanting()?,
                put_first: w.put_first,
                leads_since: w.leads_since,
            })
        })
        .collect();
    for Waiting { number, .. } in queue(waiting) {
        let alone = !listable(number) || lot.iter().any(|n| !listable(*n));
        if lot.len() >= most || (alone && !lot.is_empty()) {
            break;
        }
        lot.push(number);
    }
    // A list made anew is checked anew, so the works put first and those that lead can come first in it: each then lands
    // though a later one fails.
    // default: a work the choice reads nothing of is neither put first nor leads.
    lot.sort_by_key(|n| of(*n).map_or(rank(false, None), |w| rank(w.put_first, w.leads_since)));
    (!lot.is_empty()).then_some(lot)
}

/// The lot that would have the turn after `turn`, the lot that has it, of the works of its project that stand so: the
/// lot [`choose`] makes of the other works, none of which holds the turn; none where no other wants it. A work that
/// left a lot `turn` still names a work of is in no lot until that work has landed or left, as [`choose`] says.
pub(crate) fn following(works: &[Stands], turn: &[WorkNumber], most: usize) -> Vec<WorkNumber> {
    let waiting: Vec<Stands> = (works.iter())
        .filter(|w| !turn.contains(&w.number) && !w.holds())
        .filter(|w| {
            !(w.anew
                && w.list
                    .as_ref()
                    .is_some_and(|left| left.iter().any(|n| turn.contains(n))))
        })
        .cloned()
        .collect();
    // default: no work waits for the turn, so no lot follows.
    choose(&waiting, most).unwrap_or_default()
}

#[cfg(test)]
mod tests;
