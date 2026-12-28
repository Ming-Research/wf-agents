//! Bounded reads of stored block text, with conversations read through their own tools.

use std::sync::Arc;

use decide::{BlockId, CellId, RunId, Seq, SharedVec, Writer as RecordedWriter};
use driver::news::Words;
use driver::{Driver, Failed, Kept};
use flow::agents::{Tool, fill};
use serde::Deserialize;
use serde_json::{Number, Value, json};
use store::ItemNumber;
use work::{Actor, Time};

use crate::Refusal;

#[cfg(test)]
mod tests;

pub const NAME: &str = "item_text";

/// The limit for a whole reply, including its header, fence and continuation.
const BYTES: usize = 49_152;
/// A directory also limits the number of records it reads, even when their names are short.
const ENTRIES: usize = 32;

/// The body and its provenance, as both item-text readers take them from the source records.
pub struct Text<'a> {
    /// What the version says; of one that cannot be read, that it cannot, and why.
    pub body: Arc<str>,
    pub at: Option<Time>,
    pub by: Writer<'a>,
}

pub enum Writer<'a> {
    Person(Option<&'a Actor>),
    Outside,
    Run { cell: &'a CellId, run: RunId },
    Unknown,
}

/// Read the stored text and its provenance. Old cell conversations also had block versions.
/// The caller decides which blocks it can give. Item talk, remarks and tool results have separate records.
pub fn version<'a>(kept: Kept<'a>, block: &BlockId, number: u64) -> Option<Text<'a>> {
    let at = kept.work.records.place(block, number)?;
    text_at(kept, block, at)
}

fn text_at<'a>(kept: Kept<'a>, block: &BlockId, at: Seq) -> Option<Text<'a>> {
    let work = kept.work;
    let body = match work.content(block, at) {
        Ok(content) => content?,
        Err(why) => why.to_string().into(),
    };
    Some(with_writer(kept, block, at, body))
}

/// Read a version without treating an error message as its text.
pub fn readable_version<'a>(
    kept: Kept<'a>,
    block: &BlockId,
    number: u64,
) -> Result<Option<Text<'a>>, work::Unreadable> {
    let Some(at) = kept.work.records.place(block, number) else {
        return Ok(None);
    };
    Ok(kept
        .work
        .content(block, at)?
        .map(|body| with_writer(kept, block, at, body)))
}

fn with_writer<'a>(kept: Kept<'a>, block: &BlockId, at: Seq, body: Arc<str>) -> Text<'a> {
    let work = kept.work;
    let records = &work.records;
    let by = match decide::version_writer(records, block, at) {
        Some(RecordedWriter::Person) => Writer::Person(work.acted_for(at).map(|acted| &acted.by)),
        Some(RecordedWriter::Outside) => Writer::Outside,
        Some(RecordedWriter::Run(run)) => match records.started_of(run) {
            Some(started) => Writer::Run {
                cell: &started.cell,
                run,
            },
            None => Writer::Unknown,
        },
        None => Writer::Unknown,
    };
    Text {
        body,
        at: work.time_of(at),
        by,
    }
}

/// Cut at a UTF-8 boundary, preferring the last line if it uses at least half the room.
pub fn cut_at(text: &str, room: usize) -> usize {
    if text.len() <= room {
        return text.len();
    }
    let end = text.floor_char_boundary(room);
    match text[..end].rfind('\n') {
        Some(line) if line + 1 >= end / 2 => line + 1,
        _ => end,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    item: u64,
    block: Option<String>,
    after: Option<String>,
    versions: Option<bool>,
    before: Option<u64>,
    version: Option<u64>,
    from: Option<Number>,
}

pub(super) fn answer(driver: &Driver, tool: &Tool, input: &str) -> String {
    // default: an invalid request is refused in the tool's words.
    let Ok(request) = serde_json::from_str::<Request>(input) else {
        return tool.texts["invalid"].clone();
    };
    let from = match request.from {
        Some(offset) => {
            // default: a number outside the byte offset range is refused with the offset error.
            let Some(Ok(offset)) = offset.as_u64().map(usize::try_from) else {
                return tool.texts["invalid_offset"].clone();
            };
            Some(offset)
        }
        None => None,
    };
    let item = ItemNumber(request.item);
    let source = match driver.work_of_item(item).map(|work| driver.work_or_why(work)) {
        Some(Err(failed @ Failed::Unreadable { .. })) => return Refusal::Failed(failed).to_string(),
        Some(Ok(kept)) => driver.words(kept.head.number).map(|words| (kept, words)),
        // default: an item there is none of is unavailable, and a driver that stopped gives no item.
        _ => None,
    };
    let Some((kept, words)) = source else {
        return fill(&tool.texts["unavailable"], &[("item", &item.to_string())]);
    };
    let versions = request.versions == Some(true);
    match request.block {
        None if !versions && request.before.is_none() && request.version.is_none() && from.is_none() => {
            blocks(kept, words, tool, request.after.as_deref().map(BlockId::from).as_ref())
        }
        Some(block) if request.after.is_none() && !block.is_empty() => {
            let block = BlockId::from(block.as_str());
            let Some(readable) = words.readable_versions(&block) else {
                return fill(&tool.texts["no_block"], &[("item", &item.to_string())]);
            };
            match (versions, request.before, request.version, from) {
                (true, before, None, None) if before != Some(0) => version_list(kept, tool, &block, readable, before),
                (false, None, number, from) if from.is_none() || number.is_some() => {
                    // default: without an offset start at the first byte.
                    body(kept, tool, &block, readable, number, from.unwrap_or(0))
                }
                _ => tool.texts["invalid"].clone(),
            }
        }
        _ => tool.texts["invalid"].clone(),
    }
}

fn blocks(kept: Kept<'_>, words: &Words, tool: &Tool, after: Option<&BlockId>) -> String {
    let item = kept.item.number;
    let entries = words.readable_blocks(after).map(|(block, versions)| {
        let count = versions.len();
        let line = fill(
            &tool.texts["block"],
            &[("block", block.as_str()), ("count", &count.to_string())],
        );
        (line, json!({ "item": item.0, "after": block.as_str() }))
    });
    directory(
        tool,
        fill(&tool.texts["blocks"], &[("item", &item.to_string())]),
        entries,
    )
}

fn version_list(
    kept: Kept<'_>,
    tool: &Tool,
    block: &BlockId,
    readable: &SharedVec<Seq>,
    before: Option<u64>,
) -> String {
    let item = kept.item.number;
    let records = &kept.work.records;
    let before = before.and_then(|number| records.place(block, number));
    let end = readable.partition_point(|at| before.is_none_or(|before| *at < before));
    let entries = (0..end).rev().take(ENTRIES + 1).filter_map(|i| {
        let at = readable[i];
        let number = records.number(block, at)?;
        let line = match text_at(kept, block, at) {
            Some(text) => metadata(tool, "version", item, block, number, &text),
            None => fill(&tool.texts["no_text"], &[("version", &number.to_string())]),
        };
        Some((
            line,
            json!({ "item": item.0, "block": block.as_str(), "versions": true, "before": number }),
        ))
    });
    let head = fill(
        &tool.texts["versions"],
        &[("item", &item.to_string()), ("block", block.as_str())],
    );
    directory(tool, head, entries)
}

fn directory(tool: &Tool, mut out: String, entries: impl Iterator<Item = (String, Value)>) -> String {
    let mut entries = entries.take(ENTRIES + 1).peekable();
    if entries.peek().is_none() {
        let none = &tool.texts["none"];
        return if out.len() + 1 + none.len() <= BYTES {
            format!("{out}\n{none}")
        } else {
            tool.texts["too_large"].clone()
        };
    }
    let mut next = None;
    for _ in 0..ENTRIES {
        let Some((line, request)) = entries.next() else { break };
        let note = entries.peek().map(|_| continuation(tool, &request));
        // default: the final entry has no continuation to include in the size.
        let room = line.len() + 1 + note.as_ref().map_or(0, |note| note.len() + 1);
        if out.len() + room > BYTES {
            return match next {
                Some(note) => format!("{out}\n{note}"),
                None => tool.texts["too_large"].clone(),
            };
        }
        out.push('\n');
        out.push_str(&line);
        next = note;
    }
    match next {
        Some(note) => format!("{out}\n{note}"),
        None => out,
    }
}

fn body(
    kept: Kept<'_>,
    tool: &Tool,
    block: &BlockId,
    readable: &SharedVec<Seq>,
    number: Option<u64>,
    from: usize,
) -> String {
    let item = kept.item.number;
    let records = &kept.work.records;
    let Some(number) = number.or_else(|| readable.last().and_then(|at| records.number(block, *at))) else {
        return fill(&tool.texts["no_block"], &[("item", &item.to_string())]);
    };
    let text = records
        .place(block, number)
        .filter(|at| readable.get(readable.partition_point(|other| other < at)) == Some(at))
        .and_then(|at| text_at(kept, block, at));
    let Some(text) = text else {
        return fill(&tool.texts["no_text"], &[("version", &number.to_string())]);
    };
    let Some(rest) = text.body.get(from..) else {
        return tool.texts["invalid_offset"].clone();
    };
    let head = metadata(tool, "body", item, block, number, &text);
    let slice = |given: usize| {
        fill(
            &tool.texts["slice"],
            &[("from", &from.to_string()), ("given", &given.to_string())],
        )
    };
    let ask_from = |from: usize| {
        continuation(
            tool,
            &json!({ "item": item.0, "block": block.as_str(), "version": number, "from": from }),
        )
    };
    let overhead = head.len() + slice(rest.len()).len() + 2;
    if rest.len() <= BYTES.saturating_sub(overhead) {
        let fenced = flow::system::fenced(rest);
        if overhead + fenced.len() <= BYTES {
            return format!("{head}\n{}\n{fenced}", slice(rest.len()));
        }
    }
    let room = BYTES.saturating_sub(overhead + 1 + ask_from(text.body.len()).len());
    let end = cut_at(rest, fenced_room(rest, room));
    if end == 0 {
        return tool.texts["too_large"].clone();
    }
    format!(
        "{head}\n{}\n{}\n{}",
        slice(end),
        flow::system::fenced(&rest[..end]),
        ask_from(from + end)
    )
}

/// A fence made by `flow::system::fenced` has two delimiter lines of at least three backticks and two line breaks.
/// Find how many bytes fit before preferring a line or UTF-8 boundary in that prefix.
fn fenced_room(text: &str, room: usize) -> usize {
    let mut run = 0;
    let mut delimiter = 3;
    let mut fit = 0;
    for (i, byte) in text.bytes().take(room).enumerate() {
        run = if byte == b'`' { run + 1 } else { 0 };
        delimiter = delimiter.max(run + 1);
        if (i + 1) + 2 * delimiter + 2 > room {
            break;
        }
        fit = i + 1;
    }
    fit
}

fn continuation(tool: &Tool, request: &Value) -> String {
    fill(&tool.texts["next"], &[("request", &request.to_string())])
}

fn metadata(tool: &Tool, template: &str, item: ItemNumber, block: &BlockId, number: u64, text: &Text<'_>) -> String {
    let by = match text.by {
        Writer::Person(Some(Actor::Owner)) => tool.texts["owner"].clone(),
        Writer::Person(Some(Actor::Line { line, .. })) => line.clone(),
        Writer::Person(Some(Actor::Session(name))) => fill(&tool.texts["session"], &[("name", name)]),
        Writer::Person(Some(Actor::Architect { project, .. })) => {
            fill(&tool.texts["architect"], &[("project", project)])
        }
        Writer::Outside => tool.texts["engine"].clone(),
        Writer::Run { cell, run } => fill(
            &tool.texts["run"],
            &[("cell", cell.as_str()), ("run", &run.0.to_string())],
        ),
        Writer::Person(None) | Writer::Unknown => tool.texts["unknown"].clone(),
    };
    let at = match text.at {
        Some(time) => engine_log::utc(time.0),
        None => tool.texts["unknown"].clone(),
    };
    fill(
        &tool.texts[template],
        &[
            ("item", &item.to_string()),
            ("block", block.as_str()),
            ("version", &number.to_string()),
            ("by", &by),
            ("at", &at),
            ("size", &text.body.len().to_string()),
        ],
    )
}
