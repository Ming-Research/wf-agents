//! The view of what happened to the asking work's project's items in the last days, newest first, one line each: when,
//! which item, what (added under which items, changed, paused, let on, a text written with a reason, merged, ended at
//! the cell that ends its work, ended as merged outside the engine, cancelled, reopened), who, and the start of why.
//! What was made together, at one moment by one maker for one reason, says who and why once.
//! It reads what the item's course reads ([`super::item`]): the item's changes and its work's records.
//!
//! Past the view's room the lines are cut where one moment ends, and the note asks for the rest from the moment the
//! first line left out happened at, so that no line is lost or given twice, whatever happens meanwhile.

use std::collections::BTreeMap;

use driver::Driver;
use serde_json::json;

use super::{Said, item};
use crate::ended::{Did, EndedAt, People, Shown};
use crate::works::ItemChanged;

/// One day, in milliseconds.
const DAY_MS: u64 = 86_400_000;

/// Something that happened: when, to which item, the item as it is named, what, by whom, and the reason as a line says
/// it. Those of one moment with one maker and one reason were made together.
struct Line {
    time: u64,
    item: u64,
    named: String,
    what: String,
    by: String,
    why: String,
}

impl Line {
    fn together(&self, other: &Line) -> bool {
        (self.time, &self.by, &self.why) == (other.time, &other.by, &other.why)
    }
}

/// The lines as the view writes them, each ending in a line's end: one made alone says all of it, and those made
/// together say who and why once, over each thing done.
fn written(said: &Said<'_>, lines: &[Line]) -> String {
    let mut written = String::new();
    for batch in lines.chunk_by(Line::together) {
        match batch {
            [one] => {
                written.push_str(&said.text(
                    "recent_line",
                    &[
                        ("at", &said.moment(one.time)),
                        ("named", &one.named),
                        ("what", &one.what),
                        ("by", &one.by),
                        ("why", &one.why),
                    ],
                ));
                written.push('\n');
            }
            [first, ..] => {
                written.push_str(&said.text(
                    "recent_batch",
                    &[("at", &said.moment(first.time)), ("by", &first.by), ("why", &first.why)],
                ));
                written.push('\n');
                for line in batch {
                    written.push_str(&said.text("recent_member", &[("named", &line.named), ("what", &line.what)]));
                    written.push('\n');
                }
            }
            // default: `chunk_by` gives no empty batch.
            [] => {}
        }
    }
    written
}

/// What the view of what happened gives, in at most `room` bytes: the last `days` days, the bound's where it is 0, up
/// to the moment `to`, now where it is none.
pub(super) fn view(driver: &Driver, said: &Said<'_>, (days, to): (u64, Option<u64>), room: usize) -> String {
    let back = match days {
        0 => said.bounds.days,
        days => days,
    };
    let from = said.now.0.saturating_sub(back.saturating_mul(DAY_MS));
    // default: with no moment named, the view goes up to now.
    let to = to.unwrap_or(said.now.0).min(said.now.0);
    let project = said.project_name();
    let (from_said, to_said) = (said.moment(from), said.moment(to));
    let mut lines: Vec<Line> = happened(driver, said)
        .into_iter()
        .filter(|line| (from..=to).contains(&line.time))
        .collect();
    // Newest first; of one moment, those made together stand together, the later item first, and of one item, the
    // later line first.
    lines.reverse();
    lines.sort_by(|a, b| {
        (b.time.cmp(&a.time))
            .then_with(|| (&a.by, &a.why).cmp(&(&b.by, &b.why)))
            .then_with(|| b.item.cmp(&a.item))
    });
    if lines.is_empty() {
        return said.text(
            "recent_none",
            &[("project", &project), ("from", &from_said), ("to", &to_said)],
        );
    }
    let head = said.text(
        "recent_head",
        &[("project", &project), ("from", &from_said), ("to", &to_said)],
    );
    cut(said, &head, &lines, days, room)
}

/// The head and as many lines as fit in `room` bytes, cut where a moment ends, with the note that asks for the rest
/// from the moment it begins at. Where every line given happened at the moment the first left out did, more happened
/// at it than one view holds: those lines are given, the note says how many more of that moment are left out, and the
/// rest is asked from the moment before it.
fn cut(said: &Said<'_>, head: &str, lines: &[Line], days: u64, room: usize) -> String {
    let ask = |to: u64| json!({ "recent": days, "to": to }).to_string();
    let note = |at: usize| {
        let count = (lines.len() - at).to_string();
        said.text("recent_cut", &[("count", &count), ("ask", &ask(lines[at].time))])
    };
    let room = room.saturating_sub(head.len() + 1);
    let given = |count: usize| written(said, &lines[..count]);
    // Judged first: a line of what was made together is shorter than the note a cut adds, so all of them can fit where
    // one fewer with its note would not.
    let whole = given(lines.len());
    if whole.len() <= room {
        return format!("{head}\n{whole}");
    }
    let mut fits = 0;
    while fits < lines.len() {
        let after = match fits + 1 < lines.len() {
            true => note(fits + 1).len() + 1,
            false => 0,
        };
        if given(fits + 1).len() + after > room {
            break;
        }
        fits += 1;
    }
    let moment = lines[fits].time;
    let mut ends = fits;
    while ends > 0 && lines[ends - 1].time == moment {
        ends -= 1;
    }
    if ends > 0 {
        return format!("{head}\n{}{}\n", given(ends), note(ends));
    }
    // Every line given happened at the moment the first left out did: the lines of that moment that fit are given.
    let of_moment = lines.iter().take_while(|line| line.time == moment).count();
    let notes = |given: usize| {
        let lost = said.text(
            "recent_lost",
            &[
                ("count", &(of_moment - given).to_string()),
                ("at", &said.moment(moment)),
            ],
        );
        let rest = match of_moment < lines.len() {
            true => {
                let count = (lines.len() - of_moment).to_string();
                let ask = ask(moment.saturating_sub(1));
                format!("\n{}", said.text("recent_cut", &[("count", &count), ("ask", &ask)]))
            }
            false => String::new(),
        };
        format!("{lost}{rest}\n")
    };
    let mut count = fits;
    while count > 0 && given(count).len() + notes(count).len() > room {
        count -= 1;
    }
    format!("{head}\n{}{}", given(count), notes(count))
}

/// Everything that happened to the asking work's project's items, each as its line, in no order.
fn happened(driver: &Driver, said: &Said<'_>) -> Vec<Line> {
    // The items each item was added under: those that came to depend on it as it was added, which their change says.
    let projects: BTreeMap<u64, Option<&str>> = (driver.works())
        .map(|kept| (kept.item.number.0, kept.item.project.as_deref()))
        .collect();
    let mut under: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for kept in driver.works() {
        for change in kept.item.changes() {
            if let store::ItemChange::DependsOn(on) = &change.what
                && change.why.as_deref() == Some(driver::ADDED_UNDER)
            {
                under.entry(on.0).or_default().push(kept.item.number.0);
            }
        }
    }
    // A change that made an item of the project depend on one added under it is said by that item's adding.
    let added_under = |change: &store::Change| match &change.what {
        store::ItemChange::DependsOn(on) => {
            change.why.as_deref() == Some(driver::ADDED_UNDER) && projects.get(&on.0) == Some(&said.project)
        }
        _ => false,
    };
    let mut lines = Vec::new();
    for kept in driver
        .works()
        .filter(|kept| kept.item.project.as_deref() == said.project)
    {
        // A work whose records cannot be read is said in place of the whole view.
        let Some(of) = Shown::of(driver, &kept) else {
            continue;
        };
        let people = of.people();
        let mut found = Found {
            said,
            item: kept.item,
            people: &people,
            lines: &mut lines,
        };
        // default: an item no item was added over stands at the top of its project's tree.
        let parents = under.get(&kept.item.number.0).cloned().unwrap_or_default();
        found.added(&parents);
        for change in kept.item.changes().iter().filter(|change| !added_under(change)) {
            let what = item::changed(said, &ItemChanged::of(&change.what));
            let what = said.text("recent_changed", &[("change", &what)]);
            let by = said.actor(change.by.as_ref());
            found.push(change.at.0, what, by, change.why.as_deref());
        }
        found.records();
    }
    lines
}

/// The lines found of one item, as they are found.
struct Found<'a, 's> {
    said: &'a Said<'s>,
    item: &'a store::Item,
    people: &'a People,
    lines: &'a mut Vec<Line>,
}

impl Found<'_, '_> {
    /// A line of the item: at this time, what happened, by whom, and why where a reason was given.
    fn push(&mut self, time: u64, what: String, by: String, why: Option<&str>) {
        let said = self.said;
        let item = self.item;
        let named = said.named(item.number.0, &item.title, item.project.as_deref());
        self.lines.push(Line {
            time,
            item: item.number.0,
            named,
            what,
            by,
            why: said.reason(why),
        });
    }

    /// Its adding: under which items, by whom, and the reason given, which the pause its adding wrote keeps where it
    /// wrote one.
    fn added(&mut self, parents: &[u64]) {
        let said = self.said;
        let what = match parents {
            [] => said.text("recent_root", &[]),
            parents => said.text("recent_added", &[("items", &said.items(parents))]),
        };
        let why = (self.people.pauses.iter())
            .find(|pause| pause.what.adds)
            .and_then(|pause| pause.why.clone());
        let by = said.actor(self.people.added_by.as_ref());
        self.push(self.item.added.0, what, by, why.as_deref());
    }

    /// What its work's records say happened to it: each pause and letting on but the pause its adding wrote, each text
    /// a person wrote with a reason, each cancel, reopen and end as merged outside the engine, and its end by the
    /// engine.
    fn records(&mut self) {
        let said = self.said;
        let people = self.people;
        for pause in people.pauses.iter().filter(|pause| !pause.what.adds) {
            let what = match pause.what.paused {
                true => said.text("course_paused", &[]),
                false => said.text("course_resumed", &[]),
            };
            match pause.what.paused && pause.what.engine {
                true => self.happened(pause, what, Some(said.text("engine", &[]))),
                false => self.happened(pause, what, None),
            }
        }
        for written in &people.wrote {
            let what = said.text("course_wrote", &[("block", written.what.as_str())]);
            self.happened(written, what, None);
        }
        for cancel in &people.cancels {
            self.happened(cancel, said.text("course_cancelled", &[]), None);
        }
        for reopen in &people.reopens {
            self.happened(reopen, said.text("course_reopened", &[]), None);
        }
        for merge in &people.outside {
            let pull = said.text("pull", &[("number", &merge.what.to_string())]);
            self.happened(merge, said.text("recent_outside", &[("pull", &pull)]), None);
        }
        if let Some(ended) = &people.ended {
            let what = match ended.landed {
                true => said.text("course_merged", &[]),
                false => self.ended_at(ended),
            };
            self.push(ended.time, what, said.text("engine", &[]), None);
        }
    }

    /// The line of a thing done, by `by`, else by who the records say did it. An entry whose time the records do not
    /// keep was kept before times were, long before the days the view looks back over, and is no line of it.
    fn happened<T>(&mut self, did: &Did<T>, what: String, by: Option<String>) {
        if let Some(time) = did.time {
            // default: with no one named, whoever the records say did it.
            let by = by.unwrap_or_else(|| self.said.actor(did.by.as_ref()));
            self.push(time, what, by, did.why.as_deref());
        }
    }

    /// Where a work that ended with no merge of the engine's ended: at the cell of its last run that finished, which
    /// ends its work, as a study's ends at the cell that takes its conclusion.
    fn ended_at(&self, ended: &EndedAt) -> String {
        let said = self.said;
        let unknown = said.text("unknown", &[]);
        let (cell, title) = match &ended.cell {
            // default: a cell the version the work is on does not name, or a work on none kept, has a title not known.
            Some((cell, title)) => (cell.clone(), title.clone().unwrap_or_else(|| unknown.clone())),
            None => (unknown.clone(), unknown),
        };
        said.text("recent_ended", &[("cell", &cell), ("title", &title)])
    }
}
