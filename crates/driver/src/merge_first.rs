//! A work that main keeps sending back leads the next lot it waits for, after works put first by hand, and holds no
//! work back (the flow's `[merge_first]`, [`crate::lot::queue`]). The driver writes into the work, in the block of the
//! flow whose source is [`flow::MERGE_FIRST`], from when it leads, so that the records tell each time; when it reached
//! the count, which orders such works, is worked out from that work's records alone ([`reached`]).

use decide::{BlockId, Records, Seq, VersionView};
use flow::Compiled;
use store::WorkNumber;
use work::{Text, Time, Work};

use crate::{Driver, Held};

/// The value written from when the work leads.
pub const LEADS: &str = "leads";
/// The value of the rule before, under which the work held the others back: read where records say it, never written.
pub const OPEN: &str = "open";

/// What [`crate::turn::Turned::update`] reads of a work whose flow says when one leads: the block it is said in, and
/// since when the work has reached the count.
pub(crate) struct MergeReading<'a> {
    pub block: &'a BlockId,
    pub reached: Option<Time>,
}

/// The block of the flow whose source is [`flow::MERGE_FIRST`], where the flow says when a work leads the queue.
pub(crate) fn block_of(flow: &Compiled) -> Option<(&BlockId, &flow::Block)> {
    flow.merge_first.as_ref()?;
    (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(flow::MERGE_FIRST))
}

/// The versions of a block, in the order they were written.
pub(crate) fn versions(work: &Work, block: &BlockId) -> Vec<VersionView> {
    (decide::versions_of_blocks(&work.records, std::slice::from_ref(block)))
        .remove(block)
        // default: a block with no version has none.
        .unwrap_or_default()
}

/// Whether the work leads: the latest version of its block says it does, and since it the work was neither cancelled
/// nor merged, either of which ended it for good: a reopened work begins anew.
pub(crate) fn leads(flow: &Compiled, work: &Work) -> bool {
    block_of(flow).is_some_and(|(block, _)| said(&versions(work, block), &work.records, None, LEADS))
}

/// Whether the latest version of the block before the place `before`, or of all where none is given, says `value`, and
/// since it the work was neither cancelled nor merged.
pub(crate) fn said(versions: &[VersionView], records: &Records, before: Option<Seq>, value: &str) -> bool {
    let then = |at: Seq| before.is_none_or(|before| at < before);
    let Some(latest) = versions.iter().rev().find(|v| then(v.at)) else {
        return false;
    };
    let ended = |at: Seq| at > latest.at && then(at);
    latest.value.as_deref() == Some(value)
        && !records.cancels.iter().any(|at| ended(*at))
        && !records.outside_merges.iter().any(|merge| ended(merge.at))
        && !records.merge_landed().is_some_and(ended)
}

/// When main failed to merge into the work's branch for the time that makes it lead: the conflicts counted are those
/// after the verdict that says its content is done. None where there are not yet that many.
pub(crate) fn reached(flow: &Compiled, work: &Work) -> Option<Time> {
    let said = flow.merge_first.as_ref()?;
    // Most works have no conflict, and none is read further.
    if work.main_conflicts.len() < said.conflicts as usize {
        return None;
    }
    let done: Seq = (versions(work, &said.done).into_iter())
        .find(|v| v.value.as_deref() == Some(said.value.as_str()))?
        .at;
    let nth = (work.main_conflicts.iter())
        .filter(|c| c.at > done)
        .nth((said.conflicts as usize).saturating_sub(1))?;
    work.time_of(nth.at)
}

/// The write of the version of the work's block that says `value`, in the words the block gives it.
pub(crate) fn write(flow: &Compiled, value: &str) -> Option<engine::Event> {
    let (block, declared) = block_of(flow)?;
    Some(engine::Event::Wrote {
        block: block.clone(),
        by: decide::Outsider::Outside,
        content: flow::agents::fill(declared.writes.must(value), &[]),
        matters: true,
        value: Some(value.to_string()),
    })
}

/// What a work's records say of its place at the head of the queue at one time.
pub struct Said {
    pub work: WorkNumber,
    pub at: Time,
    /// What the version written then says, in the words of the work's flow.
    pub words: String,
}

/// A version of the block as it was written into a work, its words left where the work's are.
#[derive(Clone)]
pub(crate) struct Written {
    at: Time,
    words: Text,
}

/// Each version of the block written into the work, in the order they were written.
pub(crate) fn written(held: &Held) -> Vec<Written> {
    if held.work.main_conflicts.is_empty() {
        return Vec::new();
    }
    let Some((block, _)) = block_of(&held.flow) else {
        return Vec::new();
    };
    (versions(&held.work, block).into_iter())
        .filter_map(|version| {
            let at = held.work.time_of(version.at)?;
            Some(Written {
                at,
                words: held.work.contents.get(&(block.clone(), version.at))?.clone(),
            })
        })
        .collect()
}

impl Driver {
    /// Whether the work leads the next lot it waits for.
    pub fn leads(&self, number: WorkNumber) -> bool {
        self.works.get(&number).is_some_and(|held| held.leads_since.is_some())
    }

    /// Each version of the block written since `from`, of every work.
    pub fn merge_first_said_since(&self, from: Time) -> Vec<Said> {
        let mut said = Vec::new();
        // The works that go on, and those that ended since: no other can have had one written since `from`.
        let ended: Vec<WorkNumber> = (self.settled_ended_since(from).into_iter())
            .map(|(number, _)| number)
            .collect();
        let going = self.works.unsettled_numbered().map(|(&number, _)| number);
        let numbers: std::collections::BTreeSet<WorkNumber> = going.chain(ended).collect();
        for number in numbers {
            let left = self.works.left(&number).map(|(_, left)| left.merged_first.clone());
            let Some(all) = left.or_else(|| self.works.whole(&number).map(written)) else {
                continue;
            };
            for written in all.into_iter().filter(|written| written.at >= from) {
                // default: a version whose words cannot be read says nothing; the work's own line says it cannot be
                // read.
                if let Ok(words) = written.words.read() {
                    said.push(Said {
                        work: number,
                        at: written.at,
                        words: words.to_string(),
                    });
                }
            }
        }
        said
    }
}
