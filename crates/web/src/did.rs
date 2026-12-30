//! What a work did, a page at a time, for the part of its card that shows it (`@did`): the runs that did something,
//! newest first, each with what woke it, its batches of acts and each version it wrote that holds something. A run that
//! only read did nothing, and is in no page.
//!
//! The runs are those the driver's tally keeps as the work's records grow, each by the place of its latest doing
//! (`history::Detail::did`), so that a page is found by halving that list and reads its own runs alone, never the work's
//! whole history (principle what-grows-is-read-in-bounded-parts). The first page reaches back to the oldest run the owner
//! has not read, at most [`MOST`] of them, and gives [`READ_FIRST`] read ones before them; a later page gives the runs
//! before the oldest the page holds, or those from the oldest it holds whose run was still open, which may have done
//! more since. Whether a run is new is read from what the owner cleared, as a section of the card is, and only of an
//! item the owner follows.
//!
//! Whether each batch was made, and the item each of its adds made, are what the store kept with the batch as the
//! engine answered it, read once for the whole page; a batch answered before the store kept them says it is not known.
//! What a talk's entries name the owner said is read from the talks once for the whole page, by the route.
//!
//! Each text the page is given is cut, so that a page stays bounded whatever an agent wrote: what woke a run, the first
//! [`WOKE`] entries, each at [`TEXT_CHARS`] characters; of a run's batches the latest [`BATCHES_SHOWN`], the latest
//! first, its reason at [`WHY_CHARS`] and the engine's answer at [`ANSWER_CHARS`], those of an earlier batch at
//! [`TEXT_CHARS`]; and of their acts the first [`ACTS_SHOWN`] across the run, those of the batches that may have been
//! made first, the latest first, each act's name at [`KEY_CHARS`], what it names, its own words and the title it sets
//! at [`TEXT_CHARS`], account and line names at [`KEY_CHARS`], and the first [`SET_ITEMS`] of each list of items it
//! sets. What was left out is counted beside
//! it; the whole is on the run's page. A block at every bound takes about 96 KB, so a first page of [`MOST`] new runs
//! and [`READ_FIRST`] read ones at every bound about 10 MB, which only a hundred runs new to the owner, each at every
//! bound, come near; a page is a few KB as a rule.

use std::collections::BTreeMap;

use decide::{BlockId, Cause, HaltId, RunId, Seq};
use driver::Driver;
use driver::history::Detail;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use store::{BatchOutcome, ItemNumber, WorkNumber};
use work::{Ask, Halt, Work};

use crate::works::Broken;

/// How many runs a read gives where it is not told how many: as every list of the window grows.
pub const PAGE: usize = 10;
/// The most runs one read gives: the most new ones the first page reaches back to, as the talk's first page reaches back
/// to the oldest message the owner has not read.
pub const MOST: usize = 100;
/// How many runs the owner has read the first page gives after those they have not.
pub const READ_FIRST: usize = 3;
/// How many entries of what woke a run are given.
pub const WOKE: usize = 3;
/// How many characters of a text an agent or the owner wrote are given: one to three lines at the window's width.
pub const TEXT_CHARS: usize = 300;
/// How many characters of a batch's reason are given.
pub const WHY_CHARS: usize = 1_000;
/// How many of a run's batches are given, the latest: a run asks for one batch in a round, and a run of the architect
/// acts in a few rounds.
pub const BATCHES_SHOWN: usize = 10;
/// How many acts of a run's batches are given, those of the batches that may have been made first, the latest first:
/// above any batch seen.
pub const ACTS_SHOWN: usize = 30;
/// How many characters of the name of an act are given: above the longest the engine takes, so that only a name the
/// engine does not take is cut.
pub const KEY_CHARS: usize = 40;
/// How many characters of the engine's answer to a batch are given: a line for each act at most.
pub const ANSWER_CHARS: usize = 2_000;

/// The keys of an act that hold its own words, in the order they are looked for: what a pause kept from before holds
/// waits for, the reason of a hold, the words said on a pull request as it is closed, and what it says.
const OWN_KEYS: [&str; 4] = ["until", "reason", "comment", "text"];

/// The keys of an act that set what the owner's page says beside the item it reaches, in the order they are said: the
/// items an add stands under, those a change makes it depend on or no longer, those a pause or an add kept from before
/// holds waits for, and the item an order moves an item among what it depends on and the one it goes before.
const ITEM_SET_KEYS: [&str; 6] = [
    "under",
    "depends_on",
    "no_longer_depends_on",
    "waits_for",
    "parent",
    "before",
];

/// The other settings shown beside an act, in order (`flow/agents/tools/act.toml`).
const VALUE_SET_KEYS: [&str; 4] = ["title", "account", "hold_before_merge", "line"];

/// How many items of one key of an act are given; the rest are counted.
pub const SET_ITEMS: usize = 5;

/// The place of a talk's entry that holds the number of the message (`flow/data/talks.toml`).
const MESSAGE_PLACE: &str = "message";

/// A page of what a work did: its runs that did something, newest first; how many of all of them are new to the owner;
/// when the owner last read the item, where they follow it and have read it; and how many runs that did something come
/// before the oldest given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DidPart {
    pub blocks: Vec<DidBlock>,
    pub fresh: u64,
    pub read: Option<u64>,
    pub earlier: u64,
}

/// A run that did something: the place of its latest doing, which a later read is asked by; the run, its cell, when it
/// began and when it last did something; whether it is still open and whether it is new to the owner; what woke it, with
/// how many entries were left out; its latest batches of acts, the latest first, with how many came before them; and
/// each version it wrote that holds something.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DidBlock {
    pub at: u64,
    pub run: u64,
    pub cell: String,
    pub began: u64,
    pub time: u64,
    pub open: bool,
    pub new: bool,
    pub woke: Vec<Woke>,
    pub woke_more: u64,
    pub batches: Vec<DidBatch>,
    pub batches_more: u64,
    pub wrote: Vec<DidWrite>,
}

/// A text cut at a bound, and whether it was cut.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cut {
    pub text: String,
    pub cut: bool,
}

impl Cut {
    /// The text, cut at this many characters.
    pub fn of(text: &str, chars: usize) -> Cut {
        match text.char_indices().nth(chars) {
            Some((at, _)) => Cut {
                text: text[..at].to_string(),
                cut: true,
            },
            None => Cut {
                text: text.to_string(),
                cut: false,
            },
        }
    }
}

/// A version that woke a run, by its block and number, and what it said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Woke {
    pub block: String,
    pub version: u64,
    pub said: Said,
}

/// What a version that woke a run said: an entry of a record of entries, as the engine wrote it; the owner's words in an
/// item's talk, by the item and the message, with what they said, where the talk holds the message; or, of a block that
/// is no record of entries, the words the owner's page says of a write of it where its file gives them
/// (`[page.written]`), in the version the work is on, and none where it gives none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Said {
    Entry { text: Cut },
    Talk { item: u64, message: u64, text: Option<Cut> },
    Datum { words: Option<String> },
}

/// A batch of the tool `act` a run asked for, by its call: its reason, the acts the block has room for, how many acts
/// were left out, and the engine's answer, none while the call has none; whether it was made, as the store kept it with
/// the batch, none while the call has no answer or where it was answered before the store kept it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DidBatch {
    pub halt: u64,
    pub why: Cut,
    pub acts: Vec<DidAct>,
    pub acts_more: u64,
    pub answer: Option<Cut>,
    pub made: Option<bool>,
}

/// An act of a batch, as it was asked for: its name; what it names, as written; the item it reaches, where it names one
/// by its number, names an add of the batch by its `as`, or is an add whose number the store kept with the batch; its
/// own words; and what it set beside its item, each by its key. An add's words for the item it makes
/// are left out. An add of a batch made that reaches no item made one the store kept no number of, as before it kept
/// them; of a batch refused, it made none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DidAct {
    pub act: Cut,
    pub names: Cut,
    pub item: Option<u64>,
    pub own: Option<DidOwn>,
    pub sets: Vec<DidSet>,
}

/// An act's own words, by the key that holds them ([`OWN_KEYS`]): what its pause waits for, the words said on a pull
/// request as it is closed, or what it says; cut.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DidOwn {
    pub key: String,
    pub text: Cut,
}

/// What an act set beside its item, by its key: the items it names, the first [`SET_ITEMS`], each by its number, where
/// it names one by its number or names an add of the batch whose number the store kept, with how many more it names or
/// how many it names by no number; or a scalar setting, cut if needed. An account setting with no text clears the pin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DidSet {
    pub key: String,
    pub items: Vec<u64>,
    pub more: u64,
    pub text: Option<Cut>,
}

/// A version a run wrote that holds something, by its block and number, with what the owner's page says of the write
/// where the block's file says it (`[page.written]`) in the version the work is on, and whether the write is big.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DidWrite {
    pub block: String,
    pub version: u64,
    pub words: Option<String>,
    pub big: bool,
}

/// Which page of what a work did is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// The first page: back to the oldest run the owner has not read, at most [`MOST`], and [`READ_FIRST`] before them.
    First,
    /// The latest runs whose latest doing stands before this place.
    Before(u64),
    /// The latest runs whose latest doing stands at this place or after it.
    Since(u64),
}

impl DidPart {
    /// The page asked for of what the work of this number did, `count` runs at most where the page is no first one; none
    /// where the driver has no such work. What came of the page's batches is read from the store in one read. Talks'
    /// entries are given by the item and the message, and what the owner said in them is read from the talks afterwards
    /// ([`DidPart::talks`]).
    pub fn of(driver: &Driver, number: WorkNumber, asked: Asked, count: usize) -> Result<Option<DidPart>, Broken> {
        let Some(kept) = driver.work(number) else {
            return Ok(None);
        };
        let tally = (driver.tally(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no tally of it")))?;
        let outcomes = |calls: &[HaltId]| {
            (driver.batch_outcomes(number, calls)).map_err(|fault| {
                Broken(format!(
                    "the store cannot read what came of the batches of {number}: {fault}"
                ))
            })
        };
        DidPart::in_work(&kept, tally.detail(), asked, count, outcomes).map(Some)
    }

    /// [`DidPart::of`], of the work as the driver keeps it and what its tally keeps of its runs, what came of the page's
    /// batches read by `outcomes`, once.
    pub(crate) fn in_work(
        kept: &driver::Kept<'_>,
        detail: &Detail,
        asked: Asked,
        count: usize,
        outcomes: impl FnOnce(&[HaltId]) -> Result<BTreeMap<HaltId, BatchOutcome>, Broken>,
    ) -> Result<DidPart, Broken> {
        let did = &detail.did;
        let records = &kept.work.records;
        // Where the runs new to the owner begin in the list: none is new of an item not followed.
        let new_from = match (records.followed(), records.baseline()) {
            (false, _) => did.len(),
            (true, None) => 0,
            (true, Some(read)) => did.partition_point(|(at, _)| *at <= read),
        };
        let (from, to) = bounds(did, new_from, asked, count);
        let page = &did[from..to];
        count_did_read(page.len());
        let asking: Vec<(Vec<(HaltId, &str)>, u64)> = (page.iter())
            .map(|(_, run)| batches_asked(kept.work, detail, *run))
            .collect();
        let calls: Vec<HaltId> = (asking.iter())
            .flat_map(|(batches, _)| batches.iter().map(|(halt, _)| *halt))
            .collect();
        let outcomes = outcomes(&calls)?;
        let mut blocks = Vec::with_capacity(page.len());
        for (i, (doing, (batches, batches_more))) in page.iter().zip(asking).enumerate().rev() {
            let new = from + i >= new_from;
            // The run's batches, the latest first, their acts then bounded across them.
            let mut batches: Vec<DidBatch> = (batches.into_iter().rev().enumerate())
                .map(|(k, (halt, input))| batch_of(kept.work, (halt, input), outcomes.get(&halt), (usize::MAX, k == 0)))
                .collect();
            fit_acts(&mut batches);
            blocks.push(block_of(kept, detail, *doing, new, (batches, batches_more))?);
        }
        Ok(DidPart {
            blocks,
            fresh: (did.len() - new_from) as u64,
            read: read_at(kept.work),
            earlier: from as u64,
        })
    }

    /// The talks' entries of the page, each by the item and the message, with what the owner said there to be filled.
    pub fn talks(&mut self) -> impl Iterator<Item = (u64, u64, &mut Option<Cut>)> {
        (self.blocks.iter_mut().flat_map(|block| block.woke.iter_mut())).filter_map(|woke| match &mut woke.said {
            Said::Talk { item, message, text } => Some((*item, *message, text)),
            Said::Entry { .. } | Said::Datum { .. } => None,
        })
    }
}

#[cfg(test)]
thread_local! {
    /// How many entries of a work's records a reading of a page of what it did visited on this thread: the runs of the
    /// page, the calls of each, what woke each and what each wrote. What the test of a page's reads counts.
    static DID_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts entries a reading of a page of what a work did visited ([`DID_READ`]).
#[cfg(test)]
fn count_did_read(entries: usize) {
    DID_READ.with(|read| read.set(read.get() + entries));
}

/// Counts nothing outside the tests.
#[cfg(not(test))]
fn count_did_read(_: usize) {}

/// Where the page asked for begins and ends in the list of the runs that did something (`did`, in the order of their
/// latest doings), the runs new to the owner beginning at `new_from`: found by halving the list, so that a read visits
/// its own runs alone.
fn bounds(did: &[(Seq, RunId)], new_from: usize, asked: Asked, count: usize) -> (usize, usize) {
    match asked {
        Asked::First => {
            let first = new_from.max(did.len().saturating_sub(MOST));
            let from = if first == new_from {
                first.saturating_sub(READ_FIRST)
            } else {
                first
            };
            (from, did.len())
        }
        Asked::Before(place) => {
            let to = did.partition_point(|(at, _)| at.0 < place);
            (to.saturating_sub(count), to)
        }
        Asked::Since(place) => {
            let from = did.partition_point(|(at, _)| at.0 < place);
            (from.max(did.len().saturating_sub(count)), did.len())
        }
    }
}

/// When the owner last read the item, where they follow it: the time of the entry that set what the engine counts as
/// read, the latest clear or the follow that stands; none where the item is not followed, which has nothing new and so
/// nothing read up to, or where nothing is read.
fn read_at(work: &Work) -> Option<u64> {
    let records = &work.records;
    if !records.followed() {
        return None;
    }
    let baseline = records.baseline()?;
    let cleared = (records.clears.iter())
        .filter(|clear| clear.upto == baseline)
        .map(|clear| clear.at)
        .max();
    let followed = records
        .follow()
        .filter(|follow| follow.baseline == Some(baseline))
        .map(|follow| follow.at);
    let at = cleared.or(followed)?;
    work.time_of(at).map(|time| time.0)
}

/// The batches of the tool `act` the run asked for, each by its call with what the call was given, the latest
/// [`BATCHES_SHOWN`], and how many came before them: found among the run's own calls, as the tally keeps them.
fn batches_asked<'w>(work: &'w Work, detail: &Detail, run: RunId) -> (Vec<(HaltId, &'w str)>, u64) {
    // default: a run the tally keeps no calls of asked for none.
    let calls = detail.calls.get(&run).map(Vec::as_slice).unwrap_or_default();
    count_did_read(calls.len());
    let mut batches: Vec<(HaltId, &str)> = (calls.iter())
        .filter_map(|i| work.records.halted.get(*i))
        .filter_map(|halted| match work.halts.get(&halted.halt) {
            Some(Halt::Asked(Ask::Tool { name, input })) if name == driver::batch::ACT => {
                Some((halted.halt, input.as_str()))
            }
            _ => None,
        })
        .collect();
    let more = batches.len().saturating_sub(BATCHES_SHOWN);
    batches.drain(..more);
    (batches, more as u64)
}

/// The run that did something, at the place of its latest doing, as a block of the page, with its latest batches read
/// and how many came before them.
fn block_of(
    kept: &driver::Kept<'_>,
    detail: &Detail,
    (at, run): (Seq, RunId),
    new: bool,
    (batches, batches_more): (Vec<DidBatch>, u64),
) -> Result<DidBlock, Broken> {
    let work = kept.work;
    let records = &work.records;
    let started = (detail.started.get(&run))
        .and_then(|i| records.started.get(*i))
        .ok_or_else(|| Broken(format!("run {} did something and has no start", run.0)))?;
    let time = |at: Seq| work.time_of(at).map(|time| time.0);
    let (woke, woke_more) = woke_of(kept, started);
    let finished = (detail.finished.get(&run)).and_then(|i| records.finished.get(*i));
    let page = kept.on.outline().map(|outline| &outline.page);
    // default: a run that has not finished wrote nothing yet.
    let writes = finished.map(|finished| finished.writes.as_slice()).unwrap_or_default();
    count_did_read(writes.len());
    let wrote = (finished.into_iter())
        .flat_map(|finished| {
            (finished.writes.iter())
                .filter(|write| !write.empty)
                .map(move |w| (finished.at, w))
        })
        .map(|(at, write)| {
            let written = page
                .and_then(|page| page.get(&write.block))
                .and_then(|page| page.written.as_ref());
            DidWrite {
                block: write.block.to_string(),
                // default: a version a finish wrote is one of its block's, so it has a number; none is said as 0.
                version: decide::version_number(records, &write.block, at).unwrap_or(0),
                words: written.map(|written| written.words.clone()),
                big: written.is_some_and(|written| written.big),
            }
        })
        .collect();
    let open = !detail.finished.contains_key(&run) && !detail.abandoned.contains_key(&run);
    Ok(DidBlock {
        at: at.0,
        run: run.0,
        cell: started.cell.to_string(),
        began: time(started.at).ok_or_else(|| Broken(format!("run {} began at no time", run.0)))?,
        time: time(at).ok_or_else(|| Broken(format!("run {} did something at no time", run.0)))?,
        open,
        new,
        woke,
        woke_more,
        batches,
        batches_more,
        wrote,
    })
}

/// What woke the run, its first [`WOKE`] versions, and how many more: of each block new to it, the versions it was told
/// of, from the one after the version its cell last worked from to the one it began from; of a record of entries, each
/// such entry, as the engine wrote it; of any other block, the version it began from, by its name. Only the versions
/// given are read; the others are counted.
fn woke_of(kept: &driver::Kept<'_>, started: &decide::Started) -> (Vec<Woke>, u64) {
    let work = kept.work;
    let records = &work.records;
    let mut woke = Vec::new();
    let mut told: u64 = 0;
    count_did_read(started.because.len());
    for cause in &started.because {
        let Cause::Changed { block, was, worked, .. } = cause else {
            continue;
        };
        let Some(basis) = started.basis.get(block).copied().flatten() else {
            continue;
        };
        let Some(to) = decide::version_number(records, block, basis) else {
            continue;
        };
        let entries = kept.flow.flow.adds_entries(block);
        let last = ((*worked).or(*was)).and_then(|at| decide::version_number(records, block, at));
        // default: a cell that worked from none was told of every version up to the one it began from.
        let from = if entries { last.map_or(1, |n| n + 1) } else { to };
        if from > to {
            continue;
        }
        told += to - from + 1;
        for version in (from..=to).take(WOKE.saturating_sub(woke.len())) {
            count_did_read(1);
            let content = records
                .place(block, version)
                .and_then(|at| crate::works::said_at(work, block, at));
            let said = match (entries, content) {
                (false, _) | (true, None) => Said::Datum {
                    words: written_words(kept, block),
                },
                (true, Some(content)) => said_of(kept, block, &content),
            };
            woke.push(Woke {
                block: block.to_string(),
                version,
                said,
            });
        }
    }
    let more = told.saturating_sub(woke.len() as u64);
    (woke, more)
}

/// What an entry of a record of entries said: of the talks, the item and the message its words name; of any other, its
/// text as the engine wrote it, cut.
fn said_of(kept: &driver::Kept<'_>, block: &BlockId, content: &str) -> Said {
    let declared = kept.flow.blocks.get(block);
    let talk = declared
        .filter(|declared| declared.writers.outside.as_deref() == Some(driver::entries::TALKS))
        .and_then(|declared| {
            let item = declared.item_named(content)?.trim_start_matches('#');
            let lines = content.trim_end_matches('\n');
            let message = (declared.writes.0.iter())
                .find_map(|(_, text)| flow::agents::filled_place(text, lines, MESSAGE_PLACE))?;
            // default: an entry whose item or message is no number is shown as the engine wrote it, as any entry is.
            let (item, message) = (item.parse::<u64>().ok()?, message.parse::<u64>().ok()?);
            Some(Said::Talk {
                item,
                message,
                text: None,
            })
        });
    // default: an entry of any other record, and one of the talks that names no item and message, is shown as the
    // engine wrote it.
    talk.unwrap_or_else(|| Said::Entry {
        text: Cut::of(content, TEXT_CHARS),
    })
}

/// Bounds the acts a run's batches give, the latest batch first, to [`ACTS_SHOWN`] across them: first those of the
/// batches that may have been made, then those of the batches refused, so that a refused copy of a batch does not crowd
/// out the batch made; each batch counts the acts it leaves out.
fn fit_acts(batches: &mut [DidBatch]) {
    let mut room = ACTS_SHOWN;
    for refused in [false, true] {
        for batch in batches
            .iter_mut()
            .filter(|batch| (batch.made == Some(false)) == refused)
        {
            let kept = batch.acts.len().min(room);
            batch.acts_more += (batch.acts.len() - kept) as u64;
            batch.acts.truncate(kept);
            room -= kept;
        }
    }
}

/// A batch of the tool `act` as its call asked for it, read from what the call was given, with the engine's answer and
/// what the store kept of what came of it, none where it kept nothing; none of what it names is checked, so that a
/// batch made under other settings still reads (principle the-past-as-it-ran). It gives as many acts as `room` says, and
/// its texts at the bounds of the run's latest batch where `latest`, else at those of an earlier one.
fn batch_of(
    work: &Work,
    (halt, input): (HaltId, &str),
    outcome: Option<&BatchOutcome>,
    (room, latest): (usize, bool),
) -> DidBatch {
    let answer = (work.results.get(&halt)).map(|result| {
        result
            .read()
            // default: of an answer that cannot be read the page says so and why.
            .map_or_else(|why| why.to_string(), |answer| answer.to_string())
    });
    read_batch(halt, input, answer.as_deref(), outcome, (room, latest))
}

/// [`batch_of`], of what the call was given, the engine's answer, none while it has none, and what the store kept of
/// what came of the batch. The store keeps whether the batch was made, and the number each add gave its item; it keeps
/// nothing of a call not answered, or answered before it kept these, whose batch's acts reach no item and whose being
/// made is not known. Each add reaches the item whose number the store kept, by its place among the adds, and an act
/// that names an add by its `as` the same. The first `room` acts are given, the rest counted; the reason and the answer
/// are cut at [`WHY_CHARS`] and [`ANSWER_CHARS`] of the run's latest batch (`latest`), at [`TEXT_CHARS`] of an earlier one.
fn read_batch(
    halt: HaltId,
    input: &str,
    answer: Option<&str>,
    outcome: Option<&BatchOutcome>,
    (room, latest): (usize, bool),
) -> DidBatch {
    // default: the store kept no add's number of a batch refused or answered before it kept them, so no add reaches one.
    let adds: &[ItemNumber] = outcome.map(|outcome| outcome.adds.as_slice()).unwrap_or_default();
    // default: a call given no batch it can read is drawn with no acts and no reason, and its answer says why.
    let value: Option<Value> = serde_json::from_str(input).ok();
    let read = value.and_then(|value| {
        let why = value.get("why")?.as_str()?.to_string();
        let acts: Vec<serde_json::Map<String, Value>> = (value.get("acts")?.as_array()?.iter())
            .filter_map(|act| act.as_object().cloned())
            .collect();
        Some((why, acts))
    });
    // default: as above, a batch that does not read has no acts and no reason.
    let (why, acts) = read.unwrap_or_default();
    let names = act_names();
    // The name each add gives its item, in the order of the adds.
    let labels: Vec<Option<&str>> = (acts.iter())
        .filter(|act| act.contains_key("add"))
        .map(|act| act.get("as").and_then(Value::as_str))
        .collect();
    // The item a name in an act reaches: by its number, or an add of the batch by its `as`, whose number the store kept.
    let reaches = |names: &str| match names.trim().strip_prefix('#') {
        // default: a name of an item by no number reaches none, and the batch's answer says so.
        Some(number) => number.parse::<u64>().ok(),
        None => (labels.iter().position(|label| *label == Some(names)))
            .and_then(|k| adds.get(k))
            .map(|item| item.0),
    };
    let mut adds_seen = 0;
    let read_acts: Vec<DidAct> = (acts.iter())
        .filter_map(|fields| {
            // default: an act named by no key the engine takes is named by its first key, so that it is not passed over.
            let named = (fields.keys().find(|key| names.contains(&key.as_str())))
                .or_else(|| fields.keys().next())?
                .clone();
            let value = &fields[&named];
            // default: what an act names that is no text, as a list, is shown as it was written.
            let names = value.as_str().map_or_else(|| value.to_string(), str::to_string);
            let item = if named == "add" {
                adds_seen += 1;
                adds.get(adds_seen - 1).map(|item| item.0)
            } else if matches!(named.as_str(), "publish_notice" | "withdraw_notice") {
                None
            } else {
                reaches(&names)
            };
            let own = (OWN_KEYS.iter())
                .find_map(|key| Some((*key, fields.get(*key)?.as_str()?)))
                .map(|(key, own)| DidOwn {
                    key: key.to_string(),
                    text: Cut::of(own, TEXT_CHARS),
                });
            let sets = ITEM_SET_KEYS
                .into_iter()
                .filter_map(|key| Some(item_set_of(key, fields.get(key)?, &reaches)))
                .chain(
                    VALUE_SET_KEYS
                        .into_iter()
                        .filter_map(|key| value_set_of(key, fields.get(key)?)),
                )
                .collect();
            Some(DidAct {
                act: Cut::of(&named, KEY_CHARS),
                names: Cut::of(&names, TEXT_CHARS),
                item,
                own,
                sets,
            })
        })
        .collect();
    let acts_more = read_acts.len().saturating_sub(room) as u64;
    let (why_chars, answer_chars) = match latest {
        true => (WHY_CHARS, ANSWER_CHARS),
        false => (TEXT_CHARS, TEXT_CHARS),
    };
    DidBatch {
        halt: halt.0,
        why: Cut::of(&why, why_chars),
        acts: read_acts.into_iter().take(room).collect(),
        acts_more,
        answer: answer.map(|answer| Cut::of(answer, answer_chars)),
        made: outcome.map(|outcome| outcome.made),
    }
}

/// The items an act named, the first [`SET_ITEMS`] given and the rest counted with any that reach none.
fn item_set_of(key: &str, value: &Value, reaches: &dyn Fn(&str) -> Option<u64>) -> DidSet {
    let named: Vec<&str> = match value {
        Value::String(one) => vec![one.as_str()],
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    let reached: Vec<u64> = named.iter().filter_map(|name| reaches(name)).collect();
    DidSet {
        key: key.to_string(),
        items: reached.iter().take(SET_ITEMS).copied().collect(),
        more: (named.len() - reached.len().min(SET_ITEMS)) as u64,
        text: None,
    }
}

/// A setting of a single value. Malformed values are described by the batch's refusal.
fn value_set_of(key: &str, value: &Value) -> Option<DidSet> {
    let text = match (key, value) {
        ("title", Value::String(title)) => Some(Cut::of(title, TEXT_CHARS)),
        ("account" | "line", Value::String(name)) => Some(Cut::of(name, KEY_CHARS)),
        ("account", Value::Null) => None,
        ("hold_before_merge", Value::Bool(holds)) => Some(Cut::of(if *holds { "true" } else { "false" }, KEY_CHARS)),
        _ => return None,
    };
    Some(DidSet {
        key: key.to_string(),
        items: Vec::new(),
        more: 0,
        text,
    })
}

/// The words the owner's page says of a write of the block, where its file gives them (`[page.written]`), in the version
/// the work is on.
fn written_words(kept: &driver::Kept<'_>, block: &BlockId) -> Option<String> {
    let page = kept.on.outline()?.page.get(block)?;
    page.written.as_ref().map(|written| written.words.clone())
}

/// The names of the acts the engine takes (`service::act_tool::ACTS`).
fn act_names() -> Vec<&'static str> {
    service::act_tool::ACTS.iter().map(|(name, _)| *name).collect()
}

#[cfg(test)]
mod tests {
    //! What a page of what a work did holds: which runs a page gives, on lists made by hand; how a batch is read for the
    //! page; and, on works of a cut-down architect's flow built entry by entry, each block of a page, whether it is new,
    //! when the owner read the item, what the page reads, and how large a block at every bound is.

    use std::cell::RefCell;

    use decide::{Cleared, Finished, Follow, FollowCause, Halted, Outsider, Written};
    use flow::{Has, Source, compile};
    use work::{Moment, Time};

    use super::*;
    use crate::works::tests::{Stored, tally_of};

    /// A list of this many runs that did something, the run of each its number, at places 10 apart.
    fn did(count: u64) -> Vec<(Seq, RunId)> {
        (1..=count).map(|n| (Seq(10 * n), RunId(n))).collect()
    }

    // The first page reaches back to the oldest run the owner has not read and gives the three read before it; past
    // [`MOST`] new runs it gives the latest of them alone; of an item none of whose runs is new, the latest three. A page
    // asked before a place gives the runs before it, and one asked since a place the runs from it on, each at most the
    // count asked for. Fails where a page reaches past its bound, leaves out a new run within it, or gives a read run
    // before more new ones than it holds.
    #[test]
    fn a_page_gives_every_new_run_within_its_bound_and_the_read_ones_before_them() {
        let runs = did(200);
        assert_eq!(
            bounds(&runs, 190, Asked::First, PAGE),
            (187, 200),
            "ten new, three read"
        );
        assert_eq!(
            bounds(&runs, 50, Asked::First, PAGE),
            (100, 200),
            "a hundred of the 150 new"
        );
        assert_eq!(
            bounds(&runs, 200, Asked::First, PAGE),
            (197, 200),
            "none new, the latest three"
        );
        assert_eq!(bounds(&runs, 1, Asked::First, PAGE), (100, 200));
        assert_eq!(bounds(&runs, 2, Asked::First, PAGE), (100, 200));
        assert_eq!(bounds(&did(5), 0, Asked::First, PAGE), (0, 5), "all new");
        assert_eq!(
            bounds(&runs, 200, Asked::Before(1_000), PAGE),
            (89, 99),
            "the ten before the place"
        );
        assert_eq!(bounds(&runs, 200, Asked::Before(15), PAGE), (0, 1));
        assert_eq!(
            bounds(&runs, 200, Asked::Since(1_950), PAGE),
            (194, 200),
            "from the place on"
        );
        assert_eq!(
            bounds(&runs, 200, Asked::Since(100), PAGE),
            (190, 200),
            "the latest ten where more came"
        );
    }

    /// What the store keeps of a batch made with these adds.
    fn made(adds: &[u64]) -> BatchOutcome {
        BatchOutcome {
            made: true,
            adds: adds.iter().map(|n| ItemNumber(*n)).collect(),
        }
    }

    /// What the store keeps of a batch refused.
    fn refused() -> BatchOutcome {
        BatchOutcome {
            made: false,
            adds: Vec::new(),
        }
    }

    /// A batch of one act, a talk in the root's.
    const BATCH_TALK: &str = r##"{"why": "Answer the owner.", "acts": [{"talk": "#1", "after": 2, "text": "Done."}]}"##;

    /// A batch of an add given a name, an act that names it by the name, a pause and a talk.
    const BATCH: &str = r##"{"why": "The greeting comes next.", "acts": [
        {"add": "Greet the user", "as": "a", "level": "2", "write": {"background": "A long background."}},
        {"resume": "a"},
        {"pause": "#44", "until": "Waits for #43.", "waits_for": ["#43"]},
        {"talk": "#1", "after": 3, "text": "Done."}
    ]}"##;

    #[test]
    fn a_project_notice_batch_keeps_its_values_without_item_targets() {
        let input = r##"{"why":"Coordinate CI.","acts":[{"publish_notice":"#2407"},{"withdraw_notice":2407}]}"##;
        let batch = read_batch(HaltId(9), input, None, Some(&made(&[])), (ACTS_SHOWN, true));
        assert_eq!(batch.acts.len(), 2);
        assert_eq!(batch.acts[0].names.text, "#2407");
        assert_eq!(batch.acts[1].names.text, "2407");
        assert!(batch.acts.iter().all(|act| act.item.is_none()));
    }

    #[test]
    fn a_batch_record_shows_account_pins_merge_holds_and_the_line_of_a_session_request() {
        let input = r##"{"why": "Compare the two accounts.", "acts": [
            {"change": "#45", "account": "comparison", "hold_before_merge": true},
            {"change": "#46", "account": null, "hold_before_merge": false},
            {"new_session": "#45", "line": "engineer"},
            {"change": "#47", "account": "null"}
        ]}"##;
        let batch = read_batch(HaltId(9), input, None, Some(&made(&[])), (ACTS_SHOWN, true));
        let settings: Vec<_> = batch
            .acts
            .iter()
            .map(|act| {
                assert!(act.sets.iter().all(|set| set.items.is_empty() && set.more == 0));
                act.sets
                    .iter()
                    .map(|set| (set.key.as_str(), set.text.as_ref().map(|cut| cut.text.as_str())))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(
            settings,
            [
                vec![("account", Some("comparison")), ("hold_before_merge", Some("true"))],
                vec![("account", None), ("hold_before_merge", Some("false"))],
                vec![("line", Some("engineer"))],
                vec![("account", Some("null"))],
            ]
        );
        assert_eq!(batch.acts[2].act.text, "new_session");
    }

    // A batch is read from what its call was given: its reason and each act, by the key that names it, with the item it
    // reaches: by its number, an add by the number the store kept with the batch, and an act that names an add by its
    // `as` the same; an add's words for its item are left out. Whether it was made is what the store kept with it: a
    // batch refused reaches no item by an add; one answered before the store kept these is not known to be made, and
    // reaches none either. Fails where an add reaches no item though its number was kept, an act naming an add by its
    // `as` reaches none, the background an add writes is given to the page, or whether a batch was made is read from
    // anything but what the store kept.
    #[test]
    fn a_batch_is_read_with_the_item_each_act_reaches_and_whether_the_store_kept_it_made() {
        let answer = Some("Every act was made.\n`a` is #45.");
        let batch = read_batch(HaltId(9), BATCH, answer, Some(&made(&[45])), (ACTS_SHOWN, true));
        assert_eq!(batch.why.text, "The greeting comes next.");
        assert_eq!(batch.made, Some(true));
        let acts: Vec<(&str, Option<u64>)> = batch.acts.iter().map(|a| (a.act.text.as_str(), a.item)).collect();
        assert_eq!(
            acts,
            [
                ("add", Some(45)),
                ("resume", Some(45)),
                ("pause", Some(44)),
                ("talk", Some(1))
            ]
        );
        assert_eq!(batch.acts[0].names.text, "Greet the user");
        assert!(batch.acts[0].own.is_none(), "the add's background is given");
        assert_eq!(
            batch.acts[2]
                .own
                .as_ref()
                .map(|own| (own.key.as_str(), own.text.text.as_str())),
            Some(("until", "Waits for #43."))
        );
        assert_eq!(
            batch.acts[3]
                .own
                .as_ref()
                .map(|own| (own.key.as_str(), own.text.text.as_str())),
            Some(("text", "Done."))
        );
        let answer = Some("Every act was made.");
        let refused = read_batch(HaltId(9), BATCH, answer, Some(&refused()), (ACTS_SHOWN, true));
        assert_eq!(
            (refused.made, refused.acts[0].item),
            (Some(false), None),
            "whatever the answer's words"
        );
        let before = read_batch(HaltId(9), BATCH, answer, None, (ACTS_SHOWN, true));
        assert_eq!(
            (before.made, before.acts[0].item, before.acts[1].item),
            (None, None, None)
        );
        // While the call has no answer, the store kept nothing of it.
        assert_eq!(
            read_batch(HaltId(9), BATCH, None, None, (ACTS_SHOWN, true)).answer,
            None
        );
        // A call given no batch it can read has no acts, and its answer says why.
        let unread = read_batch(
            HaltId(9),
            "not a batch",
            Some("Nothing was done: ..."),
            None,
            (ACTS_SHOWN, true),
        );
        assert!(unread.acts.is_empty() && unread.why.text.is_empty());
    }

    // Beside the item it reaches, an act gives what it set: the items an add stands under, by their numbers or by the
    // `as` of an add of the batch, those a change makes it depend on or no longer, those a pause waits for, the first
    // [`SET_ITEMS`] of each and the rest counted with those named by no number, and the title a change gives. Fails where
    // a change says only which item it changed, or an add leaves out what it stands under.
    #[test]
    fn an_act_gives_what_it_set_beside_its_item() {
        let batch = r##"{"why": "Tidy.", "acts": [
            {"add": "Greet the user", "as": "a", "under": ["#2"]},
            {"add": "Say goodbye", "under": ["a", "#2", "b"]},
            {"change": "#3", "title": "Count the sentences", "depends_on": ["#4", "#5", "#6", "#7", "#8", "#9", "#10"]},
            {"pause": "#8", "until": "Wait.", "waits_for": ["#2"]}
        ]}"##;
        let read = read_batch(
            HaltId(9),
            batch,
            Some("Every act was made."),
            Some(&made(&[45, 46])),
            (ACTS_SHOWN, true),
        );
        let set = |key: &str, items: &[u64], more: u64, text: Option<&str>| DidSet {
            key: key.to_string(),
            items: items.to_vec(),
            more,
            text: text.map(|text| Cut::of(text, TEXT_CHARS)),
        };
        let sets: Vec<&[DidSet]> = read.acts.iter().map(|act| act.sets.as_slice()).collect();
        assert_eq!(
            sets,
            [
                &[set("under", &[2], 0, None)][..],
                &[set("under", &[45, 2], 1, None)][..],
                &[
                    set("depends_on", &[4, 5, 6, 7, 8], 2, None),
                    set("title", &[], 0, Some("Count the sentences"))
                ][..],
                &[set("waits_for", &[2], 0, None)][..],
            ]
        );
    }

    // A version of a datum that is no record of entries woke a run: it is said in the words the owner's page says of a
    // write of its block, where its file gives them, never by its name alone. Fails where the page is left to name the
    // datum by its internal name.
    #[test]
    fn a_datum_that_woke_a_run_is_said_in_its_blocks_words() {
        let flow = keeping();
        let mut grown = Grown::default();
        let entry = grown.entry("happened", "#41 merged.");
        grown.start(1, "happened", None, entry);
        let notes = grown.finish(1, true);
        grown.start(2, "notes", None, notes);
        grown.calls(2, driver::batch::ACT, BATCH_TALK, Some("Every act was made."));
        let (part, _) = page_of(&flow, &grown.work, Asked::First, PAGE, &BTreeMap::new());
        let woken = part.blocks.iter().find(|block| block.run == 2).expect("run 2 acted");
        assert_eq!(
            woken.woke,
            [Woke {
                block: "notes".to_string(),
                version: 1,
                said: Said::Datum {
                    words: Some("Wrote its notes".to_string())
                },
            }]
        );
    }

    // What an agent wrote is cut at its bound, saying so, and a text within it is given whole. Fails where a cut splits a
    // character or says a whole text was cut.
    #[test]
    fn a_text_is_cut_at_its_bound_saying_so() {
        assert_eq!(
            Cut::of("先把计数做对", 4),
            Cut {
                text: "先把计数".to_string(),
                cut: true
            }
        );
        assert_eq!(
            Cut::of("whole", 5),
            Cut {
                text: "whole".to_string(),
                cut: false
            }
        );
    }

    /// The flow of an architect cut down to what a page of what it did reads: `keep`, an agent's cell that watches the
    /// owner's words in the talks and what happened, both records of entries written from outside, the talks' entries
    /// each naming an item and a message as the engine's do (`flow/data/talks.toml`); and that writes `notes`, whose
    /// file gives the words the owner's page says of a run's write of it.
    fn keeping() -> flow::Compiled {
        keeping_with("")
    }

    /// [`keeping`], its card these names, where any are given.
    fn keeping_with(card: &str) -> flow::Compiled {
        let card = match card {
            "" => String::new(),
            names => format!("card = [{names}]\n"),
        };
        let text = format!(
            "name = \"keeping\"\norder = [\"keep\"]\n{card}[limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n"
        );
        let talks = include_str!("../../../flow/data/talks.toml");
        let parts = [
            ("lines/main.toml", ""),
            ("blocks/talks.toml", talks),
            ("blocks/happened.toml", "from = \"happened\"\nrecords_entries = true\n"),
            (
                "blocks/notes.toml",
                "shown = true\n[page.written]\nwords = \"Wrote its notes\"\n",
            ),
        ];
        let keep = "title = \"Keep\"\nkind = \"agent\"\nline = \"main\"\ntask = \"Keep.\"\n\
                    watches = [\"talks\", \"happened\"]\noutputs = [\"notes\"]\n[kinds]\n\
                    talks = { new_entries = 100 }\nhappened = { new_entries = 100 }\n";
        let mut files = test_support::texts(&parts);
        files.insert(
            flow::waits_file(),
            include_str!("../../../flow/agents/waits.toml").to_string(),
        );
        let source = Source {
            flow: text,
            cells: test_support::texts(&[("keep", keep)]),
            files,
        };
        let has = Has {
            sources: ["talks", "happened"].iter().map(|s| s.to_string()).collect(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    /// A work of the flow `keeping` built entry by entry, each at the next place, a second apart, as the engine records
    /// them.
    #[derive(Default)]
    struct Grown {
        work: Work,
        place: u64,
    }

    impl Grown {
        /// The next place, with a moment of its own.
        fn next(&mut self) -> Seq {
            self.place += 1;
            self.work.moments.push(Moment {
                from: Seq(self.place),
                at: Time(1000 * self.place),
                launch: None,
                applied: None,
            });
            Seq(self.place)
        }

        /// The engine writes an entry of the block from outside the work, with these words.
        fn entry(&mut self, block: &str, text: &str) -> Seq {
            let at = self.next();
            self.work.records.push_written(Written {
                block: block.into(),
                by: Outsider::Outside,
                matters: true,
                value: None,
                empty: false,
                said_to: None,
                exchange: None,
                at,
            });
            self.work.contents.insert((block.into(), at), text.into());
            at
        }

        /// The owner says the message of this number in the talk of the item: the engine's entry of `talks`.
        fn talked(&mut self, item: u64, message: u64) -> Seq {
            self.entry(
                "talks",
                &format!("The owner wrote message {message} in the talk of #{item}."),
            )
        }

        /// Run `run` of `keep` starts, woken by the entries of `block` after the one at `was` up to the one at `to`.
        fn start(&mut self, run: u64, block: &str, was: Option<Seq>, to: Seq) {
            let at = self.next();
            self.work.records.push_started(decide::Started {
                run: RunId(run),
                cell: "keep".into(),
                at,
                because: vec![Cause::Changed {
                    block: block.into(),
                    was,
                    worked: was,
                    behind: false,
                }],
                basis: BTreeMap::from([(BlockId::from(block), Some(to))]),
            });
        }

        /// Run `run` of `keep` starts, saying no cause, as a run started before the engine kept causes does.
        fn start_unwoken(&mut self, run: u64) {
            let at = self.next();
            self.work.records.push_started(decide::Started {
                run: RunId(run),
                cell: "keep".into(),
                at,
                because: vec![Cause::NoRecord],
                basis: BTreeMap::new(),
            });
        }

        /// The run calls a tool with this input, and the engine answers where `answer` says.
        fn calls(&mut self, run: u64, tool: &str, input: &str, answer: Option<&str>) -> HaltId {
            let at = self.next();
            let halt = HaltId(at.0);
            self.work.records.push_halted(Halted {
                halt,
                run: RunId(run),
                on: None,
                at,
            });
            let ask = Ask::Tool {
                name: tool.to_string(),
                input: input.to_string(),
            };
            self.work.halts.insert(halt, Halt::Asked(ask));
            if let Some(answer) = answer {
                let at = self.next();
                self.work.records.push_done(decide::Done { halt, at });
                self.work.results.insert(halt, answer.into());
            }
            halt
        }

        /// The run finishes, writing `notes`, holding something, where `wrote` says.
        fn finish(&mut self, run: u64, wrote: bool) -> Seq {
            let at = self.next();
            let writes = match wrote {
                true => vec![decide::Write {
                    block: "notes".into(),
                    meaning_unchanged: false,
                    value: None,
                    empty: false,
                }],
                false => Vec::new(),
            };
            if wrote {
                self.work
                    .contents
                    .insert(("notes".into(), at), "Look again at #44.".into());
            }
            self.work.records.push_finished(Finished {
                run: RunId(run),
                at,
                writes,
                dealt_with: None,
                waits_for: None,
                waits_for_questions: None,
            });
            at
        }

        /// The owner follows the item from after `baseline`, or stops following it.
        fn follow(&mut self, followed: bool, baseline: Option<Seq>) {
            let at = self.next();
            self.work.records.push_follows(Follow {
                at,
                followed,
                cause: FollowCause::Asked { why: None },
                baseline,
            });
        }

        /// The owner leaves the item, clearing what is new in it up to this place.
        fn clear(&mut self, upto: Seq) -> Seq {
            let at = self.next();
            self.work.records.push_clears(Cleared {
                at,
                upto,
                reach: Default::default(),
            });
            at
        }
    }

    /// The page asked for of this work of the flow `keeping`, its tally caught up with its records, what came of each
    /// batch read from `outcomes`; with the calls the page asked what came of, each read.
    fn page_of(
        flow: &flow::Compiled,
        work: &Work,
        asked: Asked,
        count: usize,
        outcomes: &BTreeMap<HaltId, BatchOutcome>,
    ) -> (DidPart, Vec<Vec<HaltId>>) {
        let stored = Stored::new(&flow.name);
        let on = driver::On::installed_flow(flow);
        let kept = stored.kept(flow, &on, work);
        let tally = tally_of(kept);
        let reads = RefCell::new(Vec::new());
        let read = |calls: &[HaltId]| {
            reads.borrow_mut().push(calls.to_vec());
            Ok(outcomes
                .iter()
                .filter(|(halt, _)| calls.contains(halt))
                .map(|(h, o)| (*h, o.clone()))
                .collect())
        };
        let part = DidPart::in_work(&kept, tally.detail(), asked, count, read).expect("the page is read");
        (part, reads.into_inner())
    }

    /// A work of an architect, of four runs of `keep`: run 1, woken by what happened, asks for a batch the engine made,
    /// and finishes having written nothing; run 2, woken by two of the owner's words in talks, only looks; run 3, woken
    /// by the owner's next words, writes its notes; run 4, woken by what happened next, asks for a batch the engine
    /// refused, and is still open. With the calls of runs 1 and 4, and the place of each entry, by its name.
    fn four_runs() -> (Grown, HaltId, HaltId, BTreeMap<&'static str, Seq>) {
        let mut grown = Grown::default();
        let mut at = BTreeMap::new();
        at.insert("merged", grown.entry("happened", "#41 merged."));
        grown.start(1, "happened", None, at["merged"]);
        let made = grown.calls(1, driver::batch::ACT, BATCH, Some("Every act was made.\n`a` is #45."));
        at.insert("finished 1", grown.finish(1, false));
        at.insert("first words", grown.talked(7, 2));
        at.insert("second words", grown.talked(8, 5));
        grown.start(2, "talks", None, at["second words"]);
        grown.calls(2, "look", "{}", Some("Nothing."));
        grown.finish(2, false);
        at.insert("third words", grown.talked(7, 3));
        grown.start(3, "talks", Some(at["second words"]), at["third words"]);
        at.insert("finished 3", grown.finish(3, true));
        at.insert("stuck", grown.entry("happened", "#44 is stuck."));
        grown.start(4, "happened", Some(at["merged"]), at["stuck"]);
        let refused = grown.calls(
            4,
            driver::batch::ACT,
            BATCH,
            Some("Nothing was done, as the batch was refused:"),
        );
        (grown, made, refused, at)
    }

    // Each run that did something is a block, newest first, a run that only looked in none: when it began and did its
    // latest thing, whether it is open; what woke it, an entry of what happened as the engine wrote it, and the owner's
    // words in a talk as the item and the message they name; its batch with whether the store kept it made, the add
    // reaching the item kept with it; and what it wrote, in the words its block's file gives. What came of the page's
    // batches is read once, of the page's calls alone. Of an item not followed nothing is new and nothing read. Fails
    // where a run that did nothing is given, an entry is not given as the engine wrote it or as its talk names it, a
    // batch is read twice or by another's outcome, or a write loses its block's words.
    #[test]
    fn a_page_gives_each_run_that_did_something_with_what_woke_it_its_batch_and_what_it_wrote() {
        let flow = keeping();
        let (grown, made_call, refused_call, at) = four_runs();
        let outcomes = BTreeMap::from([(made_call, made(&[45])), (refused_call, refused())]);
        let (part, reads) = page_of(&flow, &grown.work, Asked::First, PAGE, &outcomes);
        assert_eq!(
            reads,
            [vec![made_call, refused_call]],
            "what came of the batches is read once"
        );
        let runs: Vec<u64> = part.blocks.iter().map(|block| block.run).collect();
        assert_eq!(runs, [4, 3, 1], "run 2 only looked");
        assert_eq!((part.fresh, part.read, part.earlier), (0, None, 0));
        assert!(
            part.blocks.iter().all(|block| !block.new),
            "a block is new of an item not followed"
        );
        let [four, three, one] = &part.blocks[..] else {
            panic!("three blocks: {part:?}")
        };
        // Run 4 is open, its latest doing its call; its batch was refused.
        assert!(four.open);
        assert_eq!(four.at, refused_call.0);
        assert_eq!(
            (four.batches.len(), four.batches[0].made, four.batches[0].acts[0].item),
            (1, Some(false), None)
        );
        assert_eq!(
            four.woke,
            [Woke {
                block: "happened".to_string(),
                version: 2,
                said: Said::Entry {
                    text: Cut::of("#44 is stuck.", TEXT_CHARS)
                },
            }]
        );
        // Run 3, woken by the owner's third words alone, wrote its notes in the words of its block's file.
        assert!(!three.open);
        assert_eq!(three.at, at["finished 3"].0);
        let talk = |item, message| Said::Talk {
            item,
            message,
            text: None,
        };
        assert_eq!(three.woke.iter().map(|w| &w.said).collect::<Vec<_>>(), [&talk(7, 3)]);
        assert_eq!(three.woke_more, 0);
        assert_eq!(
            three.wrote,
            [DidWrite {
                block: "notes".to_string(),
                version: 1,
                words: Some("Wrote its notes".to_string()),
                big: false,
            }]
        );
        assert!(three.batches.is_empty());
        // Run 1, ended, made its batch: the add reaches the item the store kept, and the act naming it the same.
        assert_eq!(one.at, made_call.0);
        assert_eq!((one.began, one.time), (1000 * (at["merged"].0 + 1), 1000 * made_call.0));
        let items: Vec<Option<u64>> = one.batches[0].acts.iter().map(|act| act.item).collect();
        assert_eq!(items, [Some(45), Some(45), Some(44), Some(1)]);
        assert_eq!(one.batches[0].made, Some(true));
        assert!(one.wrote.is_empty());
        // The talks' entries of the page are given to be filled with what the owner said.
        let mut part = part;
        let talks: Vec<(u64, u64)> = part.talks().map(|(item, message, _)| (item, message)).collect();
        assert_eq!(talks, [(7, 3)]);
    }

    // A run under way that acts again stands at its latest doing: read again since the place of the block that held
    // it, it is given once, at the top, with both its batches, the latest first; the page before that place gives the
    // runs before it, not it again. Fails where a run under way is given twice, or keeps the place of its first
    // doing.
    #[test]
    fn a_run_under_way_that_acts_again_is_read_again_since_its_block_and_given_once_at_the_top() {
        let flow = keeping();
        let (mut grown, _, refused_call, _) = four_runs();
        let again = grown.calls(4, driver::batch::ACT, BATCH, None);
        let none = BTreeMap::new();
        let (since, reads) = page_of(&flow, &grown.work, Asked::Since(refused_call.0), PAGE, &none);
        let runs: Vec<(u64, u64)> = since.blocks.iter().map(|block| (block.run, block.at)).collect();
        assert_eq!(runs, [(4, again.0)]);
        let halts: Vec<u64> = since.blocks[0].batches.iter().map(|batch| batch.halt).collect();
        assert_eq!(halts, [again.0, refused_call.0], "both batches, the latest first");
        assert_eq!(
            since.blocks[0].batches[0].answer, None,
            "the engine has not answered it yet"
        );
        assert_eq!(reads, [vec![refused_call, again]], "the batches given are read");
        let (before, _) = page_of(&flow, &grown.work, Asked::Before(again.0), PAGE, &none);
        let runs: Vec<u64> = before.blocks.iter().map(|block| block.run).collect();
        assert_eq!(runs, [3, 1]);
        assert_eq!(before.earlier, 0);
    }

    // A block is new where the owner follows the item and its run's latest doing stands after what the owner read; the
    // page says when the owner read it, the clear that set what is read, or the follow; with everything new, as of an
    // item followed with nothing read, it says no time. Once the owner stops following the item, nothing is new and
    // nothing read, though a clear stands. Fails where a block of an item not followed is new, or the page gives a time
    // read of an item not followed.
    #[test]
    fn a_block_is_new_after_what_the_owner_read_of_an_item_followed_and_of_none_not_followed() {
        let flow = keeping();
        let (mut grown, _, _, at) = four_runs();
        let none = BTreeMap::new();
        let new = |part: &DidPart| {
            part.blocks
                .iter()
                .map(|block| (block.run, block.new))
                .collect::<Vec<_>>()
        };
        grown.follow(true, None);
        let (part, _) = page_of(&flow, &grown.work, Asked::First, PAGE, &none);
        assert_eq!(new(&part), [(4, true), (3, true), (1, true)]);
        assert_eq!((part.fresh, part.read), (3, None), "everything new, nothing read");
        let cleared = grown.clear(at["finished 3"]);
        let (part, _) = page_of(&flow, &grown.work, Asked::First, PAGE, &none);
        assert_eq!(new(&part), [(4, true), (3, false), (1, false)]);
        assert_eq!((part.fresh, part.read), (1, Some(1000 * cleared.0)));
        grown.follow(false, None);
        let (part, _) = page_of(&flow, &grown.work, Asked::First, PAGE, &none);
        assert_eq!(new(&part), [(4, false), (3, false), (1, false)]);
        assert_eq!(
            (part.fresh, part.read),
            (0, None),
            "the clear stands, and the item is not followed"
        );
    }

    // Where the card names what the work did, the work's summary gives the place of its latest change, and the part as
    // new while the latest doing stands after what the owner read of the item they follow; a card that does not name it
    // gives neither, so that no other work's summary changes. Fails where the summary leaves out a change of what the
    // work did that the page reads again by, counts the part new after the owner read it, or says either of a card
    // that does not show it.
    #[test]
    fn the_summary_says_where_what_the_work_did_changed_and_whether_it_is_new_only_where_its_card_shows_it() {
        let shown = keeping_with("\"@did\", \"notes\"");
        let (mut grown, _, refused_call, at) = four_runs();
        grown.follow(true, Some(at["finished 3"]));
        let said = |flow: &flow::Compiled, work: &Work| {
            let stored = Stored::new(&flow.name);
            let on = driver::On::installed_flow(flow);
            let kept = stored.kept(flow, &on, work);
            let tally = tally_of(kept);
            crate::works::did_of(&kept, tally.detail())
        };
        let part = crate::works::Region::Part {
            part: "did".to_string(),
        };
        assert_eq!(said(&shown, &grown.work), (Some(refused_call.0), Some(part)));
        grown.clear(Seq(refused_call.0));
        assert_eq!(said(&shown, &grown.work), (Some(refused_call.0), None), "read");
        assert_eq!(said(&keeping(), &grown.work), (None, None), "a card that shows it not");
    }

    /// A work of `runs` runs of `keep`, each asking for a batch the engine answers and finishing; the owner follows the
    /// item and has read everything. The latest six runs, twice [`READ_FIRST`], which the pages of the test read, were
    /// each woken by four entries of what happened before it, of which it was told every one, looked at something, and
    /// wrote its notes; each run before them came after one entry, says no cause, as runs started before the engine kept
    /// causes do, and did nothing more, since a build with its checks on builds the records' index anew for each cause
    /// and each write the tally checks and each version a page reads, which would make the long work slow to read
    /// without changing what a page visits.
    fn long_work(runs: u64) -> Work {
        let mut grown = Grown::default();
        let mut last = None;
        let read = (2 * READ_FIRST) as u64;
        for run in 1..=runs {
            let on_a_page = run + read > runs;
            let entries: Vec<Seq> = (0..if on_a_page { 4 } else { 1 })
                .map(|n| grown.entry("happened", &format!("Entry {n} of run {run}.")))
                .collect();
            let to = *entries.last().expect("an entry");
            match on_a_page {
                true => grown.start(run, "happened", last, to),
                false => grown.start_unwoken(run),
            }
            last = Some(to);
            if on_a_page {
                grown.calls(run, "look", "{}", Some("Nothing."));
            }
            grown.calls(run, driver::batch::ACT, BATCH, Some("Every act was made."));
            grown.finish(run, on_a_page);
        }
        let end = Seq(grown.place);
        grown.follow(true, Some(end));
        grown.work
    }

    // A page reads its own runs alone: the first page, and the page before it, visit as many entries of a work of 45
    // runs as of a work of 10, each run's calls found where the tally keeps them, never by reading the work's calls
    // through, and of what woke it only the entries given, the rest counted. Fails where a page reads the work's other
    // runs, their calls or the entries no page gives, which grow with the work's age.
    #[test]
    fn a_page_of_what_a_work_did_reads_as_much_of_a_long_work_as_of_a_short_one() {
        let flow = keeping();
        let on = driver::On::installed_flow(&flow);
        let stored = Stored::new(&flow.name);
        let visited = |runs: u64| {
            let work = long_work(runs);
            let kept = stored.kept(&flow, &on, &work);
            let tally = tally_of(kept);
            // The first page, and the three runs before it.
            let read = |asked: Asked| {
                let before = DID_READ.with(std::cell::Cell::get);
                let part = DidPart::in_work(&kept, tally.detail(), asked, READ_FIRST, |_| Ok(BTreeMap::new()))
                    .expect("the page is read");
                (part, DID_READ.with(std::cell::Cell::get) - before)
            };
            let (first, read_first) = read(Asked::First);
            assert_eq!(first.blocks.len(), READ_FIRST, "nothing new, the latest three");
            assert_eq!(
                (first.blocks[0].woke.len(), first.blocks[0].woke_more),
                (WOKE, 4 - WOKE as u64)
            );
            let oldest = first.blocks.last().expect("a block").at;
            let (before, read_before) = read(Asked::Before(oldest));
            assert_eq!(before.blocks.len(), READ_FIRST);
            (read_first, read_before)
        };
        let (short, long) = (visited(10), visited(45));
        assert_eq!(long, short, "a page of the long work read more of it");
        // Each run visited: itself, its two calls, its cause, the entries given and its one write.
        let each = 1 + 2 + 1 + WOKE + 1;
        assert_eq!(short, (READ_FIRST * each, READ_FIRST * each));
    }

    // A block is a run, and gives every batch the run asked for, the latest first, each act of each with the item it
    // reaches: a run's first round added #45 and cancelled #12, and its second only talked, and the block gives all
    // three acts; a return that asked for two batches, the second refused, gives the second's refusal and the first's
    // acts. Fails where a block gives only its latest batch, so that what an earlier round did is not on the page.
    #[test]
    fn a_block_gives_every_batch_of_its_run_the_latest_first() {
        let flow = keeping();
        let mut grown = Grown::default();
        let entry = grown.entry("happened", "#41 merged.");
        grown.start(1, "happened", None, entry);
        let first = r##"{"why": "Tidy.", "acts": [{"add": "Greet the user"}, {"cancel": "#12"}]}"##;
        let added = grown.calls(1, driver::batch::ACT, first, Some("Every act was made."));
        let talked = grown.calls(1, driver::batch::ACT, BATCH_TALK, Some("Every act was made."));
        let second = grown.calls(1, driver::batch::ACT, first, Some("Nothing was done: a second batch."));
        grown.finish(1, false);
        let outcomes = BTreeMap::from([(added, made(&[45])), (talked, made(&[])), (second, refused())]);
        let (part, _) = page_of(&flow, &grown.work, Asked::First, PAGE, &outcomes);
        let block = &part.blocks[0];
        // Each batch by its call, whether it was made, and each act by its name with the item it reaches.
        type Read<'a> = (u64, Option<bool>, Vec<(&'a str, Option<u64>)>);
        let batches: Vec<Read<'_>> = (block.batches.iter())
            .map(|batch| {
                let acts = batch.acts.iter().map(|act| (act.act.text.as_str(), act.item)).collect();
                (batch.halt, batch.made, acts)
            })
            .collect();
        assert_eq!(
            batches,
            [
                (second.0, Some(false), vec![("add", None), ("cancel", Some(12))]),
                (talked.0, Some(true), vec![("talk", Some(1))]),
                (added.0, Some(true), vec![("add", Some(45)), ("cancel", Some(12))]),
            ]
        );
        assert_eq!(block.batches_more, 0);
        assert_eq!(
            block.batches[0].answer.as_ref().map(|answer| answer.text.as_str()),
            Some("Nothing was done: a second batch.")
        );
    }

    // The acts a block gives are bounded across its run's batches, those of the latest batch first: two batches of
    // twenty acts give the latest's twenty and the earlier's first ten, the rest counted. Fails where a run of many
    // batches gives more acts than the block has room for, or the latest batch's acts give way to an earlier's.
    #[test]
    fn a_blocks_acts_are_bounded_across_its_batches_the_latest_first() {
        let flow = keeping();
        let mut grown = Grown::default();
        let entry = grown.entry("happened", "#41 merged.");
        grown.start(1, "happened", None, entry);
        let twenty = |from: u64| {
            let acts: Vec<String> = (from..from + 20).map(|n| format!("{{\"resume\": \"#{n}\"}}")).collect();
            format!("{{\"why\": \"Let them on.\", \"acts\": [{}]}}", acts.join(", "))
        };
        grown.calls(1, driver::batch::ACT, &twenty(100), Some("Every act was made."));
        grown.calls(1, driver::batch::ACT, &twenty(200), Some("Every act was made."));
        grown.finish(1, false);
        let (part, _) = page_of(&flow, &grown.work, Asked::First, PAGE, &BTreeMap::new());
        let given: Vec<(usize, u64, Option<u64>)> = (part.blocks[0].batches.iter())
            .map(|batch| {
                (
                    batch.acts.len(),
                    batch.acts_more,
                    batch.acts.first().and_then(|act| act.item),
                )
            })
            .collect();
        assert_eq!(given, [(20, 0, Some(200)), (10, 10, Some(100))]);
    }

    // A refused copy of a batch does not crowd out the batch made: the acts of the batches that may have been made are
    // given first within the bound, then those of the batches refused, each still drawn latest first. A made batch of
    // twenty acts and a refused copy of it after give the made one's twenty and the copy's ten. Fails where the copy's
    // acts, refused, take the room of the acts made.
    #[test]
    fn a_blocks_acts_go_first_to_the_batches_that_may_have_been_made() {
        let flow = keeping();
        let mut grown = Grown::default();
        let entry = grown.entry("happened", "#41 merged.");
        grown.start(1, "happened", None, entry);
        let acts: Vec<String> = (100..120).map(|n| format!("{{\"resume\": \"#{n}\"}}")).collect();
        let twenty = format!("{{\"why\": \"Let them on.\", \"acts\": [{}]}}", acts.join(", "));
        let made_call = grown.calls(1, driver::batch::ACT, &twenty, Some("Every act was made."));
        let copy = grown.calls(
            1,
            driver::batch::ACT,
            &twenty,
            Some("Nothing was done: a second batch."),
        );
        grown.finish(1, false);
        let outcomes = BTreeMap::from([(made_call, made(&[])), (copy, refused())]);
        let (part, _) = page_of(&flow, &grown.work, Asked::First, PAGE, &outcomes);
        let given: Vec<(u64, usize, u64)> = (part.blocks[0].batches.iter())
            .map(|batch| (batch.halt, batch.acts.len(), batch.acts_more))
            .collect();
        assert_eq!(given, [(copy.0, 10, 10), (made_call.0, 20, 0)]);
    }

    // A block at every bound, of text one byte a character, takes no more room than its bounds give it: what woke it,
    // its latest batches with the first acts across them, each act's name, what it names and its own words at their
    // bounds with what it set, the latest batch's reason and the engine's answer at theirs and an earlier batch's at a
    // text's; so a first page of [`MOST`] new runs and [`READ_FIRST`] read ones at every bound takes under 10 MB. Fails
    // where a text an agent wrote reaches the page uncut, or a list of them is given whole.
    #[test]
    fn a_block_at_every_bound_takes_no_more_room_than_its_bounds_give_it() {
        let flow = keeping();
        let long = |c: char, n: usize| c.to_string().repeat(n);
        let mut grown = Grown::default();
        let entries: Vec<Seq> = (0..2 * WOKE)
            .map(|_| grown.entry("happened", &long('h', 3 * TEXT_CHARS)))
            .collect();
        grown.start(1, "happened", None, *entries.last().expect("the entries"));
        let act = |n: usize| {
            let mut act = serde_json::Map::new();
            act.insert(long('k', 3 * KEY_CHARS), Value::from(long('n', 3 * TEXT_CHARS)));
            act.insert("until".to_string(), Value::from(long('u', 3 * TEXT_CHARS)));
            act.insert("n".to_string(), Value::from(n));
            // Each key that sets items names three times as many as are given, each of the largest number.
            let items: Vec<Value> = (0..3 * SET_ITEMS)
                .map(|_| Value::from(format!("#{}", u64::MAX)))
                .collect();
            for key in ITEM_SET_KEYS {
                act.insert(key.to_string(), Value::from(items.clone()));
            }
            act.insert("title".to_string(), Value::from(long('t', 3 * TEXT_CHARS)));
            act.insert("account".to_string(), Value::from(long('a', 3 * KEY_CHARS)));
            act.insert("hold_before_merge".to_string(), Value::from(false));
            act.insert("line".to_string(), Value::from(long('l', 3 * KEY_CHARS)));
            Value::Object(act)
        };
        let input = serde_json::json!({
            "why": long('w', 3 * WHY_CHARS),
            "acts": (0..2 * ACTS_SHOWN).map(act).collect::<Vec<_>>(),
        })
        .to_string();
        for _ in 0..2 * BATCHES_SHOWN {
            grown.calls(1, driver::batch::ACT, &input, Some(&long('a', 3 * ANSWER_CHARS)));
        }
        grown.finish(1, true);
        let (part, _) = page_of(&flow, &grown.work, Asked::First, PAGE, &BTreeMap::new());
        let block = &part.blocks[0];
        assert_eq!(
            (block.woke_more, block.batches.len(), block.batches_more),
            (WOKE as u64, BATCHES_SHOWN, BATCHES_SHOWN as u64)
        );
        let given: usize = block.batches.iter().map(|batch| batch.acts.len()).sum();
        assert_eq!((given, block.batches[0].acts_more), (ACTS_SHOWN, ACTS_SHOWN as u64));
        // The room of the fields' names, the numbers and the marks of each part, at most: the latest batch's texts at
        // their bounds, each earlier one's at a text's; each act's sets, each item a number of twenty digits.
        let marks = 150;
        let lists = ITEM_SET_KEYS.len() * (SET_ITEMS * 21 + 100);
        let values = TEXT_CHARS + 2 * KEY_CHARS + 5 + VALUE_SET_KEYS.len() * 100;
        let act = KEY_CHARS + 2 * TEXT_CHARS + marks + lists + values;
        let latest = WHY_CHARS + ANSWER_CHARS + marks;
        let earlier = (BATCHES_SHOWN - 1) * (2 * TEXT_CHARS + marks);
        let bound = WOKE * (TEXT_CHARS + marks) + latest + earlier + ACTS_SHOWN * act + 3 * marks;
        let room = serde_json::to_string(block).expect("the block is written").len();
        assert!(room <= bound, "{room} bytes, past {bound}");
        let page = bound * (MOST + READ_FIRST);
        assert!(page < 10_000_000, "a page at every bound takes {page} bytes");
    }
}
