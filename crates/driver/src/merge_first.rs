//! A work that main keeps sending back merges before the others of its project (the flow's `[merge_first]`): while it
//! does, no other work of the project but one put first in the queue by hand begins a lot ([`crate::lot::choose`]). The driver writes into the work, in the
//! block of the flow whose source is [`flow::MERGE_FIRST`], when it begins and when it stops before the work has ended,
//! so that the records tell each time; a work that ends while it merges first stops with it. When it begins is worked
//! out from that work's records alone ([`reached`]), and which work of a project is picked, from them all.

use decide::{BlockId, Records, Seq, VersionView};
use flow::Compiled;
use store::WorkNumber;
use work::{Text, Time, Work};

use crate::{Driver, Held};

/// The value of the block while the work merges first.
pub const OPEN: &str = "open";
/// The value written where the work has not merged in time.
pub const TIMEOUT: &str = "timeout";
/// The value written where the work cannot go on, so that it keeps no other waiting.
pub const STOPPED: &str = "stopped";

/// The block of the flow whose source is [`flow::MERGE_FIRST`], where the flow says when a work merges first.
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

/// Since when the work has merged first: none where the latest version of its block does not say it does, or a person
/// stopped the work after it, which ended it for good: a reopened work begins anew.
pub(crate) fn since(flow: &Compiled, work: &Work) -> Option<Time> {
    let (block, _) = block_of(flow)?;
    let versions = versions(work, block);
    said_first(&versions, &work.records, None)
        .then(|| work.time_of(versions.last()?.at))
        .flatten()
}

/// Whether a work merged first before the place `before`, or does now where none is given, as the versions of its block
/// say: the latest of them then says it does, and since it the work was neither cancelled nor merged.
pub(crate) fn said_first(versions: &[VersionView], records: &Records, before: Option<Seq>) -> bool {
    let then = |at: Seq| before.is_none_or(|before| at < before);
    let Some(latest) = versions.iter().rev().find(|v| then(v.at)) else {
        return false;
    };
    let ended = |at: Seq| at > latest.at && then(at);
    latest.value.as_deref() == Some(OPEN)
        && !records.cancels.iter().any(|at| ended(*at))
        && !records.outside_merges.iter().any(|merge| ended(merge.at))
        && !records.merge_landed().is_some_and(ended)
}

/// The longest the work merges first, from when it began to.
pub(crate) fn until(flow: &Compiled, since: Time) -> Option<Time> {
    let minutes = u64::from(flow.merge_first.as_ref()?.minutes);
    Some(Time(since.0.saturating_add(minutes * 60_000)))
}

/// When main failed to merge into the work's branch for the time that makes it merge first: the conflicts counted are
/// those after the verdict that says its content is done, and after the latest time it did not merge in time. None where
/// there are not yet that many.
pub(crate) fn reached(flow: &Compiled, work: &Work) -> Option<Time> {
    let said = flow.merge_first.as_ref()?;
    let (block, _) = block_of(flow)?;
    // Most works have no conflict, and none is read further.
    if work.main_conflicts.len() < said.conflicts as usize {
        return None;
    }
    let done: Seq = (versions(work, &said.done).into_iter())
        .find(|v| v.value.as_deref() == Some(said.value.as_str()))?
        .at;
    let timed_out = (versions(work, block).into_iter().rev())
        .find(|v| v.value.as_deref() == Some(TIMEOUT))
        .map(|v| v.at);
    // default: a work that never merged first out of time counts from its verdict.
    let from = timed_out.map_or(done, |at| at.max(done));
    let nth = (work.main_conflicts.iter())
        .filter(|c| c.at > from)
        .nth((said.conflicts as usize).saturating_sub(1))?;
    work.time_of(nth.at)
}

/// The write of the version of the work's block that says `value`, in the words the block gives it.
pub(crate) fn write(flow: &Compiled, value: &str) -> Option<engine::Event> {
    let said = flow.merge_first.as_ref()?;
    let (block, declared) = block_of(flow)?;
    let minutes = said.minutes.to_string();
    Some(engine::Event::Wrote {
        block: block.clone(),
        by: decide::Outsider::Outside,
        content: flow::agents::fill(declared.writes.must(value), &[("minutes", &minutes)]),
        matters: true,
        value: Some(value.to_string()),
    })
}

/// One beginning or end of a work's merging first, as its records keep it.
pub struct Said {
    pub work: WorkNumber,
    pub at: Time,
    /// What the version written then says, in the words of the work's flow.
    pub words: String,
    /// The latest the work merges first until, of a beginning; none of an end.
    pub until: Option<Time>,
}

/// A beginning or end of merging first as it was written into a work, its words left where the work's are.
#[derive(Clone)]
pub(crate) struct Written {
    at: Time,
    words: Text,
    until: Option<Time>,
}

/// Each beginning and end of merging first written into the work, in the order they were written.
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
                until: (version.value.as_deref() == Some(OPEN))
                    .then(|| until(&held.flow, at))
                    .flatten(),
            })
        })
        .collect()
}

impl Driver {
    /// The latest time the work merges first until, where it does.
    pub fn merges_first_until(&self, number: WorkNumber) -> Option<Time> {
        let held = self.works.get(&number)?;
        until(&held.flow, held.first_since?)
    }

    /// Each beginning and end of merging first written since `from`, of every work. An end a work came to by ending is
    /// not written: the line that says the work ended says it.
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
                        until: written.until,
                    });
                }
            }
        }
        said
    }
}
