//! The view of what in the asking work's project waits on the owner, from the one list the page counts
//! ([`waiting_on_owner`]): each wait of the works of the project's items, by item, a question named with its version.

use std::borrow::Cow;

use decide::BlockId;
use driver::Driver;
use service::Levels;
use store::WorkNumber;

use super::{Said, cut_at, fit, shortened};
use crate::works::{Ends, EveryWork, Item, waiting_on_owner};

const ELLIPSIS: &str = "…";

/// What the view of what waits on the owner gives, in at most `room` bytes.
pub(super) fn view(driver: &Driver, levels: &Levels, said: &Said<'_>, room: usize) -> String {
    let every = EveryWork::with(driver, said.at_once(driver));
    let items: Vec<Item> = (driver.works())
        .filter(|kept| kept.item.project.as_deref() == said.project)
        .map(|kept| Item::of(kept, driver, &every, levels, said.now))
        .collect();
    let waits = waiting_on_owner(&items, said.project);
    let project = said.project_name();
    let unknown = said.text("unknown", &[]);
    let lines: Vec<String> = (waits.works.iter())
        .map(|(item, wait)| {
            let question = match &wait.ends {
                Ends::Answer { question, version } => {
                    // default: a question of a cell with no questions of its own has a version not known.
                    let version = version.map_or_else(|| unknown.clone(), |version| version.to_string());
                    said.text("owner_question", &[("name", question), ("version", &version)])
                }
                _ => String::new(),
            };
            let named = said.named(item.number, &item.title, item.project.as_deref());
            said.text(
                "owner_line",
                &[("named", &named), ("why", wait.why.trim_end()), ("question", &question)],
            )
        })
        .collect();
    let head = match lines.len() {
        0 => said.text("owner_none", &[("project", &project)]),
        count => said.text("owner_head", &[("project", &project), ("count", &count.to_string())]),
    };
    fit(&head, &lines, room, |at| {
        said.text("left", &[("count", &(lines.len() - at).to_string())])
    })
}

/// The position of a question version within the ordered list, even after the question leaves it.
pub(super) type ReservationCursor = (WorkNumber, BlockId, u64);

pub(super) fn reservation_cursor(text: &str) -> Option<ReservationCursor> {
    let (work, datum_and_version) = text.split_once('/')?;
    let (datum, version) = datum_and_version.rsplit_once('/')?;
    // default: a malformed cursor is refused by the view parser.
    let work = WorkNumber(work.parse().ok()?);
    // default: a malformed cursor is refused by the view parser.
    let version = version.parse().ok()?;
    let cursor = (work, BlockId::from(datum), version);
    (!datum.is_empty() && cursor.2 > 0).then_some(cursor)
}

/// Current reservations include questions the owner can answer ahead of a gate.
pub(super) fn reserved(
    driver: &Driver,
    said: &Said<'_>,
    after: Option<ReservationCursor>,
    (room, alone): (usize, impl FnOnce() -> usize),
) -> String {
    let head = said.text("reserved_head", &[("project", &said.project_name())]);
    let candidates = driver
        .works()
        .filter(|kept| kept.item.project.as_deref() == said.project && kept.on.end().is_none())
        .filter(|kept| after.as_ref().is_none_or(|(work, ..)| kept.head.number >= *work))
        .flat_map(|kept| {
            let mut reservations = decide::questions::unanswered(&kept.work.records, None)
                .into_iter()
                .filter_map(|(name, question)| {
                    let at = question.latest.at;
                    let remark = work::remark::reservation_on(kept.work, at)?;
                    let version = kept.question_version(&question.latest.cell, at)?;
                    let datum = kept.cell(&question.latest.cell)?.questions.as_ref()?;
                    let cursor = (kept.head.number, datum.clone(), version);
                    after.as_ref().is_none_or(|after| &cursor > after).then_some((
                        cursor,
                        kept.item.number,
                        name,
                        &remark.text,
                    ))
                })
                .collect::<Vec<_>>();
            reservations.sort_unstable_by(|(left, ..), (right, ..)| left.cmp(right));
            reservations
        });
    let mut candidates = candidates.peekable();
    let mut lines = Vec::new();
    let mut positions = Vec::new();
    let mut bytes = head.len() + 1;
    while let Some((cursor, item, question, basis)) = candidates.next() {
        let item = item.to_string();
        let version = cursor.2.to_string();
        let row = |question, basis| {
            said.text(
                "reserved_line",
                &[
                    ("item", &item),
                    ("question", question),
                    ("version", &version),
                    ("basis", basis),
                ],
            )
        };
        let question = clip_field(question, 400);
        let basis = shortened(basis, 400);
        let mut line = row(&question, &basis);
        if lines.is_empty() {
            // A later row can move to the next page. The first must fit alongside its continuation.
            let footer_bytes = candidates
                .peek()
                // default: the last row needs no continuation.
                .map_or(0, |_| reservation_more(said, &cursor).len() + 1);
            let overhead = bytes + 1 + footer_bytes;
            let line_room = room.saturating_sub(overhead);
            if overhead + line.len() > room {
                let least_question = clip_field(&question, ELLIPSIS.len());
                let least_basis = clip_field(&basis, ELLIPSIS.len());
                let least_line = row(&least_question, &least_basis);
                let needed = overhead + least_line.len();
                if needed > room {
                    let alone = alone();
                    let notice = if needed <= alone {
                        said.text("reserved_cut", &[])
                    } else {
                        said.text("reserved_bound", &[("bytes", &alone.to_string())])
                    };
                    return if bytes + notice.len() <= room {
                        format!("{head}\n{notice}")
                    } else {
                        notice[..cut_at(&notice, room)].to_string()
                    };
                }
                let fields = room - needed + least_question.len() + least_basis.len();
                let question_room = (fields / 2)
                    .max(fields.saturating_sub(basis.len()))
                    .clamp(least_question.len(), fields - least_basis.len());
                let question = clip_field(&question, question_room);
                let basis = clip_field(&basis, fields.saturating_sub(question.len()));
                line = row(&question, &basis);
                if line.len() > line_room {
                    line = least_line;
                }
            }
        }
        bytes += line.len() + 1;
        lines.push(line);
        positions.push(cursor);
        if bytes > room {
            break;
        }
    }
    if lines.is_empty() {
        return said.text("reserved_none", &[]);
    }
    // The first line and its continuation fit, so a cut here always follows a displayed line.
    fit(&head, &lines, room, |at| reservation_more(said, &positions[at - 1]))
}

fn reservation_more(said: &Said<'_>, (work, datum, version): &ReservationCursor) -> String {
    let request = serde_json::json!([{
        "owner": 0,
        "reserved": true,
        "after_reservation": format!("{}/{datum}/{version}", work.0),
    }])
    .to_string();
    said.text("reserved_more", &[("request", &request)])
}

/// A clipped preview keeps its ellipsis, for which the caller leaves room.
fn clip_field(text: &str, room: usize) -> Cow<'_, str> {
    if text.len() <= room {
        Cow::Borrowed(text)
    } else {
        let text_room = room.saturating_sub(ELLIPSIS.len());
        Cow::Owned(format!("{}{ELLIPSIS}", &text[..cut_at(text, text_room)]))
    }
}
