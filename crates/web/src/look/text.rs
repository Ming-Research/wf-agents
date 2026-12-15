//! The view of a text: a version of a block of an item whole, the latest unless one is named, with its number, who
//! wrote it and when, from a byte of it on; past the view's room it is cut, and says the view that gives the rest of
//! the same version.

use decide::{BlockId, Outsider};
use driver::Driver;
use serde_json::json;

use super::{Said, char_start, cut_at};
use crate::works::actor_of;

/// What the view of a text gives, in at most `room` bytes.
pub(super) fn view(
    driver: &Driver,
    said: &Said<'_>,
    (item, block, version, from): (u64, &str, Option<u64>, usize),
    room: usize,
) -> String {
    let Some(kept) = driver.works().find(|kept| kept.item.number.0 == item) else {
        let why = said.text("no_item", &[("item", &store::ItemNumber(item).to_string())]);
        return said.text("refused", &[("why", &why)]);
    };
    let work = kept.work;
    let records = &work.records;
    let id = BlockId::from(block);
    let named = said.named(item, &kept.item.title, kept.item.project.as_deref());
    let count = records.next_number(&id) - 1;
    if count == 0 {
        return said.text("no_versions", &[("named", &named), ("block", block)]);
    }
    // default: with no version named, the latest is given, as the tool's words say.
    let number = version.unwrap_or(count);
    let place = records.place(&id, number);
    let Some((at, content)) = place.and_then(|at| Some((at, work.contents.get(&(id.clone(), at))?))) else {
        let (number, count) = (number.to_string(), count.to_string());
        return said.text(
            "no_text",
            &[
                ("named", &named),
                ("version", &number),
                ("block", block),
                ("count", &count),
            ],
        );
    };
    // Who wrote it: a person, by who where that was kept; the engine, from outside the work; or a cell, by its run.
    let written = records.written.iter().find(|w| w.at == at && w.block == id);
    let by = match written {
        Some(written) if written.by == Outsider::Person => match actor_of(work, at) {
            Some(actor) => said.actor(Some(&actor)),
            None => said.text("actor_unknown", &[]),
        },
        Some(_) => said.text("engine", &[]),
        None => {
            let run = records.finished.iter().find(|f| f.at == at).map(|f| f.run);
            let cell = run.and_then(|run| records.started.iter().find(|s| s.run == run));
            match (run, cell) {
                (Some(run), Some(started)) => said.text(
                    "run_by",
                    &[("cell", &started.cell.to_string()), ("run", &run.0.to_string())],
                ),
                _ => said.text("unknown", &[]),
            }
        }
    };
    let head = said.text(
        "text_head",
        &[
            ("block", block),
            ("named", &named),
            ("version", &number.to_string()),
            ("count", &count.to_string()),
            ("by", &by),
            ("at", &said.moment_of(work.time_of(at).map(|time| time.0))),
            ("bytes", &content.len().to_string()),
        ],
    );
    if from > content.len() || (from == content.len() && from > 0) {
        let (from, size) = (from.to_string(), content.len().to_string());
        return format!("{head}\n{}", said.text("past_end", &[("from", &from), ("size", &size)]));
    }
    let from = char_start(content, from);
    let rest = &content[from..];
    if head.len() + 1 + rest.len() <= room {
        return format!("{head}\n{rest}");
    }
    let ask = |from: usize| json!({ "text": item, "block": block, "version": number, "from": from });
    // The note, a line of its own, as long as any note of this text can be, and the end of the line it follows.
    let note = said.cut(content.len(), &ask(content.len())).len() + 2;
    let taken = cut_at(rest, room.saturating_sub(head.len() + 1 + note));
    let cut = said.cut(rest.len() - taken, &ask(from + taken));
    format!("{head}\n{}\n{cut}", &rest[..taken])
}
