//! What a work did, a page at a time, for the part of its card that shows it (`@did`): the runs that did something,
//! newest first, each with what woke it, each batch of acts it asked for and each version it wrote that holds
//! something. A run that only read did nothing, and is in no page.
//!
//! The runs are those the driver's tally keeps as the work's records grow, each by the place of its latest doing
//! (`history::Detail::did`), so that a page is found by halving that list and reads its own runs alone, never the work's
//! whole history (principle what-grows-is-read-in-bounded-parts). The first page reaches back to the oldest run the owner
//! has not read, at most [`MOST`] of them, and gives [`READ_FIRST`] read ones before them; a later page gives the runs
//! before the oldest the page holds, or those from the oldest it holds whose run was still open, which may have done
//! more since. Whether a run is new is read from what the owner cleared, as a section of the card is.
//!
//! Each text the page is given is cut, so that a page stays bounded whatever an agent wrote: what woke a run, the first
//! [`WOKE`] entries, each at [`TEXT_CHARS`] characters; a batch's reason at [`WHY_CHARS`], each act's own words at
//! [`TEXT_CHARS`], the first [`ACTS_SHOWN`] acts; and the engine's answer at [`ANSWER_CHARS`]. What was left out is
//! counted beside it; the whole is on the run's page.

use decide::{BlockId, Cause, RunId, Seq};
use driver::Driver;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use store::{ItemNumber, WorkNumber};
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
/// How many acts of a batch are given: above any batch seen.
pub const ACTS_SHOWN: usize = 30;
/// How many characters of the engine's answer to a batch are given: a line for each act at most.
pub const ANSWER_CHARS: usize = 2_000;

/// The keys of an act that hold its own words, in the order they are looked for: what its pause waits for, the words
/// said on a pull request as it is closed, and what it says.
const OWN_KEYS: [&str; 3] = ["until", "comment", "text"];

/// The source outside the work whose entries are the owner's words in an item's talk, each naming the item and the
/// message (`flow/data/talks.toml`).
const TALKS: &str = "talks";

/// The place of a talk's entry that holds the number of the message (`flow/data/talks.toml`).
const MESSAGE_PLACE: &str = "message";

/// A page of what a work did: its runs that did something, newest first; how many of all of them are new to the owner;
/// when the owner last read the item, where they have; and how many runs that did something come before the oldest
/// given.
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
/// how many entries were left out; each batch of acts it asked for; and each version it wrote that holds something.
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
/// item's talk, by the item and the message, with what they said, where the talk holds the message; or nothing more than
/// the block's name, of a block that is no record of entries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Said {
    Entry { text: Cut },
    Talk { item: u64, message: u64, text: Option<Cut> },
    Datum,
}

/// A batch of the tool `act` a run asked for, by its call: its reason, its acts, how many acts were left out, and the
/// engine's answer, none while the call has none; whether it was made, as the answer says it, none while it has none.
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
/// own words, cut; and the names of its other keys. An add's words for the item it makes are left out. An add of a batch
/// made that reaches no item made one the store kept no number of, as before it kept them; of a batch refused, it made
/// none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DidAct {
    pub act: String,
    pub names: String,
    pub item: Option<u64>,
    pub own: Option<Cut>,
    pub keys: Vec<String>,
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
    /// where the driver has no such work. Talks' entries are given by the item and the message, and what the owner said
    /// in them is read from the talks afterwards ([`DidPart::talks`]).
    pub fn of(driver: &Driver, number: WorkNumber, asked: Asked, count: usize) -> Result<Option<DidPart>, Broken> {
        let Some(kept) = driver.work(number) else {
            return Ok(None);
        };
        let tally = (driver.tally(number))
            .ok_or_else(|| Broken(format!("the driver shows {number} and has no tally of it")))?;
        let detail = tally.detail();
        let did = &detail.did;
        let records = &kept.work.records;
        let followed = records.followed();
        let baseline = records.baseline();
        // Where the runs new to the owner begin in the list: none is new of an item not followed.
        let new_from = match (followed, baseline) {
            (false, _) => did.len(),
            (true, None) => 0,
            (true, Some(read)) => did.partition_point(|(at, _)| *at <= read),
        };
        let (from, to) = bounds(did, new_from, asked, count);
        let acting = Acting::of(&kept);
        let mut blocks = Vec::with_capacity(to - from);
        for (i, (at, run)) in did[from..to].iter().enumerate().rev() {
            let new = from + i >= new_from;
            blocks.push(block_of(driver, &kept, detail, (*at, *run), new, &acting)?);
        }
        Ok(Some(DidPart {
            blocks,
            fresh: (did.len() - new_from) as u64,
            read: read_at(kept.work),
            earlier: from as u64,
        }))
    }

    /// The talks' entries of the page, each by the item and the message, with what the owner said there to be filled.
    pub fn talks(&mut self) -> impl Iterator<Item = (u64, u64, &mut Option<Cut>)> {
        (self.blocks.iter_mut().flat_map(|block| block.woke.iter_mut())).filter_map(|woke| match &mut woke.said {
            Said::Talk { item, message, text } => Some((*item, *message, text)),
            Said::Entry { .. } | Said::Datum => None,
        })
    }
}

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

/// When the owner last read the item: the time of the entry that set what the engine counts as read, the latest clear
/// or the follow that stands; none where nothing is read.
fn read_at(work: &Work) -> Option<u64> {
    let records = &work.records;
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

/// What the engine's tool `act` says of a batch it made, as the version the work is on keeps its file: the words its
/// answer to a batch made begins with, by which a batch is told made from refused.
struct Acting {
    made: Option<String>,
}

impl Acting {
    fn of(kept: &driver::Kept<'_>) -> Acting {
        let path = format!("../{}/tools/{}.toml", flow::agents::AGENTS_DIR, driver::batch::ACT);
        let text = (kept.flow.files.iter()).find(|(file, _)| *file == path);
        // default: a version that keeps no such file, or one that does not read, gives no words to tell a batch made
        // by, and whether each batch was made is said as not known.
        let table = text.and_then(|(_, text)| toml::from_str::<toml::Table>(text).ok());
        let made = (table.as_ref()).and_then(|table| table.get("texts")?.get("made")?.as_str().map(str::to_string));
        Acting { made }
    }

    /// Whether the batch was made, as its answer says; none where the version keeps no words to tell it by.
    fn made(&self, answer: &str) -> Option<bool> {
        let made = self.made.as_deref()?;
        Some(answer.lines().next() == Some(made))
    }
}

/// The run that did something, at the place of its latest doing, as a block of the page.
fn block_of(
    driver: &Driver,
    kept: &driver::Kept<'_>,
    detail: &driver::history::Detail,
    (at, run): (Seq, RunId),
    new: bool,
    acting: &Acting,
) -> Result<DidBlock, Broken> {
    let work = kept.work;
    let records = &work.records;
    let started = (detail.started.get(&run))
        .and_then(|i| records.started.get(*i))
        .ok_or_else(|| Broken(format!("run {} did something and has no start", run.0)))?;
    let time = |at: Seq| work.time_of(at).map(|time| time.0);
    let (woke, woke_more) = woke_of(kept, started);
    let batches = (detail.calls.get(&run).into_iter().flatten())
        .filter_map(|i| records.halted.get(*i))
        .filter_map(|halted| match work.halts.get(&halted.halt) {
            Some(Halt::Asked(Ask::Tool { name, input })) if name == driver::batch::ACT => Some((halted.halt, input)),
            _ => None,
        })
        .map(|(halt, input)| batch_of(driver, kept.head.number, halt, input, work, acting))
        .collect::<Result<_, _>>()?;
    let finished = (detail.finished.get(&run)).and_then(|i| records.finished.get(*i));
    let page = kept.on.outline().map(|outline| &outline.page);
    let wrote = (finished.into_iter())
        .flat_map(|finished| {
            finished
                .writes
                .iter()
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
        wrote,
    })
}

/// What woke the run, its first [`WOKE`] versions, and how many more: of each block new to it, the versions it was told
/// of, from the one after the version its cell last worked from to the one it began from; of a record of entries, each
/// such entry, as the engine wrote it; of any other block, the version it began from, by its name.
fn woke_of(kept: &driver::Kept<'_>, started: &decide::Started) -> (Vec<Woke>, u64) {
    let work = kept.work;
    let records = &work.records;
    let mut told: Vec<(BlockId, u64, bool)> = Vec::new();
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
        if !entries {
            told.push((block.clone(), to, false));
            continue;
        }
        let last = ((*worked).or(*was)).and_then(|at| decide::version_number(records, block, at));
        // default: a cell that worked from none was told of every version up to the one it began from.
        let from = last.map_or(1, |n| n + 1);
        told.extend((from..=to).map(|n| (block.clone(), n, true)));
    }
    let more = told.len().saturating_sub(WOKE) as u64;
    let woke = (told.into_iter().take(WOKE))
        .map(|(block, version, entry)| {
            let content = records
                .place([&block], version)
                .and_then(|at| work.contents.get(&(block.clone(), at)));
            let said = match (entry, content) {
                (false, _) | (true, None) => Said::Datum,
                (true, Some(content)) => said_of(kept, &block, content),
            };
            Woke {
                block: block.to_string(),
                version,
                said,
            }
        })
        .collect();
    (woke, more)
}

/// What an entry of a record of entries said: of the talks, the item and the message its words name; of any other, its
/// text as the engine wrote it, cut.
fn said_of(kept: &driver::Kept<'_>, block: &BlockId, content: &str) -> Said {
    let declared = kept.flow.blocks.get(block);
    let talk = declared
        .filter(|declared| declared.writers.outside.as_deref() == Some(TALKS))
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

/// A batch of the tool `act` as its call asked for it, read from what the call was given, with the engine's answer;
/// none of what it names is checked, so that a batch made under other settings still reads (principle
/// the-past-as-it-ran). Each add reaches the item whose number the store kept with the batch, and an act that names an
/// add by its `as` the same.
fn batch_of(
    driver: &Driver,
    number: WorkNumber,
    halt: decide::HaltId,
    input: &str,
    work: &Work,
    acting: &Acting,
) -> Result<DidBatch, Broken> {
    let answer = work.results.get(&halt).map(|result| result.to_string());
    let adds = (driver.adds_of(number, halt)).map_err(|fault| {
        Broken(format!(
            "the store cannot read the items call {} added: {fault}",
            halt.0
        ))
    })?;
    Ok(read_batch(halt, input, answer.as_deref(), &adds, acting))
}

/// [`batch_of`], of what the call was given, the engine's answer, none while it has none, and the number each add of the
/// batch gave its item, as the store kept them. The store keeps none for a batch with no add, for one refused, and for
/// one made before it kept them: the acts the call was given tell the first, and whether the answer says the batch was
/// made tells the other two apart, so that an add of a batch made reaches no item only where its number was not kept.
fn read_batch(
    halt: decide::HaltId,
    input: &str,
    answer: Option<&str>,
    adds: &[ItemNumber],
    acting: &Acting,
) -> DidBatch {
    let made = answer.and_then(|answer| acting.made(answer));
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
            } else if let Some(number) = names.trim().strip_prefix('#') {
                // default: an act that names an item by no number reaches none, and its answer says so.
                number.parse::<u64>().ok()
            } else {
                (labels.iter().position(|label| *label == Some(names.as_str())))
                    .and_then(|k| adds.get(k))
                    .map(|item| item.0)
            };
            let own_key = OWN_KEYS
                .iter()
                .find(|key| fields.get(**key).is_some_and(Value::is_string));
            let own = own_key
                .and_then(|key| fields[*key].as_str())
                .map(|own| Cut::of(own, TEXT_CHARS));
            let keys = (fields.keys())
                .filter(|key| **key != named && Some(key.as_str()) != own_key.copied() && key.as_str() != "write")
                .cloned()
                .collect();
            Some(DidAct {
                act: named,
                names: Cut::of(&names, TEXT_CHARS).text,
                item,
                own,
                keys,
            })
        })
        .collect();
    let acts_more = read_acts.len().saturating_sub(ACTS_SHOWN) as u64;
    DidBatch {
        halt: halt.0,
        why: Cut::of(&why, WHY_CHARS),
        acts: read_acts.into_iter().take(ACTS_SHOWN).collect(),
        acts_more,
        answer: answer.map(|answer| Cut::of(answer, ANSWER_CHARS)),
        made,
    }
}

/// The names of the acts the engine takes (`service::act_tool::ACTS`).
fn act_names() -> Vec<&'static str> {
    service::act_tool::ACTS.iter().map(|(name, _)| *name).collect()
}

#[cfg(test)]
mod tests {
    //! What a page of what a work did holds, on lists and batches made by hand: which runs a page gives, and how a batch
    //! is read for the page.

    use decide::HaltId;

    use super::*;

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

    /// The words the engine's tool `act` answers a batch made with, as its file says them.
    fn acting() -> Acting {
        Acting {
            made: Some("Every act was made.".to_string()),
        }
    }

    // A batch is read from what its call was given: its reason and each act, by the key that names it, with the item it
    // reaches: by its number, an add by the number the store kept with the batch, and an act that names an add by its
    // `as` the same; an add's words for its item are left out, and its other keys named. Whether it was made is what
    // its answer begins with. Fails where an add reaches no item though its number was kept, an act naming an add by
    // its `as` reaches none, or the background an add writes is given to the page.
    #[test]
    fn a_batch_is_read_with_the_item_each_act_reaches_and_whether_it_was_made() {
        let input = r##"{"why": "The greeting comes next.", "acts": [
            {"add": "Greet the user", "as": "a", "level": "2", "write": {"background": "A long background."}},
            {"resume": "a"},
            {"pause": "#44", "until": "Waits for #43.", "waits_for": ["#43"]},
            {"talk": "#1", "after": 3, "text": "Done."}
        ]}"##;
        let made = read_batch(
            HaltId(9),
            input,
            Some("Every act was made.\n`a` is #45."),
            &[ItemNumber(45)],
            &acting(),
        );
        assert_eq!(made.why.text, "The greeting comes next.");
        assert_eq!(made.made, Some(true));
        let acts: Vec<(&str, Option<u64>)> = made.acts.iter().map(|a| (a.act.as_str(), a.item)).collect();
        assert_eq!(
            acts,
            [
                ("add", Some(45)),
                ("resume", Some(45)),
                ("pause", Some(44)),
                ("talk", Some(1))
            ]
        );
        assert_eq!(made.acts[0].keys, ["as", "level"], "the add's background is given");
        assert_eq!(
            made.acts[2].own.as_ref().map(|own| own.text.as_str()),
            Some("Waits for #43.")
        );
        assert_eq!(made.acts[2].keys, ["waits_for"]);
        assert_eq!(made.acts[3].own.as_ref().map(|own| own.text.as_str()), Some("Done."));
        // Refused, the batch added nothing, and its adds reach no item.
        let refused = read_batch(
            HaltId(9),
            input,
            Some("Nothing was done, as the batch was refused:"),
            &[],
            &acting(),
        );
        assert_eq!(refused.made, Some(false));
        assert_eq!(refused.acts[0].item, None);
        // Made before the store kept the numbers of its adds, the batch is made, and its adds reach no item.
        let made_before = read_batch(HaltId(9), input, Some("Every act was made."), &[], &acting());
        assert_eq!(made_before.made, Some(true));
        assert_eq!((made_before.acts[0].item, made_before.acts[1].item), (None, None));
        // While the call has no answer, whether it was made is not known.
        assert_eq!(read_batch(HaltId(9), input, None, &[], &acting()).made, None);
        // A call given no batch it can read has no acts, and its answer says why.
        let unread = read_batch(HaltId(9), "not a batch", Some("Nothing was done: ..."), &[], &acting());
        assert!(unread.acts.is_empty() && unread.why.text.is_empty());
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
        let acts: Vec<String> = (0..40).map(|n| format!("{{\"resume\": \"#{n}\"}}")).collect();
        let input = format!(
            "{{\"why\": \"{}\", \"acts\": [{}]}}",
            "w".repeat(2_000),
            acts.join(", ")
        );
        let batch = read_batch(HaltId(1), &input, None, &[], &acting());
        assert_eq!((batch.acts.len(), batch.acts_more), (ACTS_SHOWN, 10));
        assert_eq!((batch.why.text.chars().count(), batch.why.cut), (WHY_CHARS, true));
    }
}
