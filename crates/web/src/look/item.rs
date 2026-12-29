//! The view of one item, in the parts and order the design gives (`docs/the-architect-in-the-flow.md`, "The tools"):
//! its head, what its work does now, its talk, its card, its other blocks, what it depends on and what depends on it,
//! its open questions, its course, its pull request and its latest runs. The talk comes before the card, and each datum
//! of the card is cut at its bound, so that a long card does not push the talk out of the view's room: the owner's
//! words are what an architect reads an item for most. It is worked out from the work's page as the owner's page has
//! it ([`WorkPage::of`]), so that both read one work. Talks and remarks are given of an item of the asking work's own
//! project only.
//!
//! Each part is a head and entries, the earliest first. The whole view gives each part's latest entries where the part
//! is bounded, each cut at the part's bound where it has one, and every part in order within the view's room; where one
//! does not fit, the view is cut there, and says for that part and each after it the view that gives it, from the byte
//! of the part it stopped at. A part asked on its own gives its entries whole, from the byte asked.

use decide::{BlockId, Seq};
use driver::{Driver, Kept};
use serde_json::{Value, json};
use service::Levels;

use super::{Said, ago, char_start, cut_at};
use crate::ended::Shown;
use crate::record::{Entry, Found, Record, RecordChange, Walk};
use crate::works::{
    Back, Broken, Continues, ItemChanged, Now, QuestionPage, Run, RunEnd, Step, WorkPage, Writer, actor_of, added_by,
};

/// The parts of an item's view, in the order the view gives them.
pub(super) const PARTS: [&str; 10] = [
    "head",
    "now",
    "talk",
    "card",
    "blocks",
    "dependencies",
    "questions",
    "course",
    "pull",
    "runs",
];

/// A part of the view: what heads it, and its entries in order, the earliest first, each ending its last line. The
/// whole view gives only the latest `shown` of them, each cut at `each` bytes where that is given. A part read before a
/// time (`before`), as the course is, is asked again with that time for the rest of it.
struct Part {
    name: &'static str,
    head: String,
    entries: Vec<String>,
    shown: usize,
    each: Option<usize>,
    before: Option<u64>,
}

/// One part of an item asked on its own: its name, the byte of it it is given from, and of the course, the time it is
/// read before, where one is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Asked {
    pub(super) name: String,
    pub(super) from: usize,
    pub(super) before: Option<u64>,
}

impl Part {
    /// A part given whole in the whole view.
    fn whole(name: &'static str, head: String, entries: Vec<String>) -> Part {
        Part {
            name,
            head,
            entries,
            shown: usize::MAX,
            each: None,
            before: None,
        }
    }

    /// Its entries one after another, as a part asked on its own reads them.
    fn body(&self) -> String {
        self.entries.concat()
    }

    /// The byte of the body its entry of this place begins at.
    fn offset(&self, entry: usize) -> usize {
        self.entries[..entry].iter().map(String::len).sum()
    }
}

/// What the view of an item gives, in at most `room` bytes: the whole item, or one part of it from a byte on, the
/// course read before a time where one is asked.
pub(super) fn view(
    driver: &Driver,
    levels: &Levels,
    said: &Said<'_>,
    (item, part): (u64, Option<Asked>),
    room: usize,
) -> String {
    let work = driver.work_of_item(store::ItemNumber(item));
    let Some(kept) = work.and_then(|work| driver.work(work)) else {
        let why = said.text("no_item", &[("item", &store::ItemNumber(item).to_string())]);
        return said.text("refused", &[("why", &why)]);
    };
    // Only the course is read before a time: the whole view reads it from its latest entry.
    let before = part.as_ref().and_then(|asked| asked.before);
    let parts = parts(driver, levels, said, kept, before);
    match part {
        None => whole(said, item, &parts, room),
        // Where a part could not be read, the current state and the read error are together under `now`.
        Some(Asked { name, from, .. }) => match parts.iter().find(|p| p.name == name) {
            Some(part) => one(said, item, part, from, room),
            // default: the part of what it does now is always made.
            None => match parts.iter().find(|p| p.name == "now") {
                Some(now) => one(said, item, now, 0, room),
                None => String::new(),
            },
        },
    }
}

pub(super) fn recipients(
    driver: &Driver,
    said: &Said<'_>,
    item: store::ItemNumber,
    (room, alone): (usize, impl FnOnce() -> usize),
) -> String {
    let unavailable = || said.text("recipients_unavailable", &[]);
    let Some(project) = said.project else {
        return unavailable();
    };
    if driver.project_of_item(item).flatten().as_deref() != Some(project) {
        return unavailable();
    }
    let Some(work) = driver.work_of_item(item) else {
        return unavailable();
    };
    let kept = match driver.work_or_why(work) {
        Ok(kept) => kept,
        Err(failed) => return said.text("refused", &[("why", &service::failed_words(&failed))]),
    };
    let roles = driver::conversation::recipients(kept, &work::talk::Who::Architect);
    let names = roles.iter().map(work::talk::Who::name).collect::<Vec<_>>().join(", ");
    let latest = match work::talk::latest(kept.work) {
        0 => said.text("recipients_empty", &[]),
        n => said.text("recipients_latest", &[("n", &n.to_string())]),
    };
    let mut result = said.text("recipients", &[("roles", &names), ("latest", &latest)]);
    match merge_notice(said, kept) {
        Ok(Some(notice)) => {
            result.push('\n');
            result.push_str(&notice);
        }
        Ok(None) => {}
        Err(why) => return said.text("refused", &[("why", &why.0)]),
    }
    if result.len() <= room {
        return result;
    }
    let alone = alone();
    if result.len() > alone {
        let ask = json!({"item": item.0, "before": 0});
        return said.text(
            "recipients_bound",
            &[("bytes", &alone.to_string()), ("ask", &ask.to_string())],
        );
    }
    let ask = json!({"item": item.0, "part": "recipients"});
    said.text("recipients_incomplete", &[("ask", &ask.to_string())])
}

/// The view that gives the part of the item from this byte on, read before the time the part was read before, where it
/// was.
fn ask(item: u64, part: &Part, from: usize) -> Value {
    match part.before {
        Some(before) => json!({ "item": item, "part": part.name, "before": before, "from": from }),
        None => json!({ "item": item, "part": part.name, "from": from }),
    }
}

/// The longest note that says the part is cut: as long as any note of it can be.
fn longest_note(said: &Said<'_>, item: u64, part: &Part) -> usize {
    let size = part.body().len();
    said.cut(size, &ask(item, part, size)).len()
}

/// One part asked on its own: its head and its entries whole, from the byte asked on, cut at the room.
fn one(said: &Said<'_>, item: u64, part: &Part, from: usize, room: usize) -> String {
    let body = part.body();
    if from > body.len() || (from == body.len() && from > 0) {
        let size = body.len().to_string();
        return said.text("past_end", &[("from", &from.to_string()), ("size", &size)]);
    }
    let from = char_start(&body, from);
    let rest = &body[from..];
    if part.head.len() + rest.len() <= room {
        return format!("{}{rest}", part.head);
    }
    // The note, a line of its own, and the end of the line it follows.
    let note = longest_note(said, item, part) + 2;
    let taken = cut_at(rest, room.saturating_sub(part.head.len() + note));
    let cut = said.cut(rest.len() - taken, &ask(item, part, from + taken));
    format!("{}{}\n{cut}\n", part.head, &rest[..taken])
}

/// The whole view: every part in order, each with its latest entries where it is bounded; where a part does not fit,
/// the view is cut there, and says for it and for each part after it the view that gives the rest.
fn whole(said: &Said<'_>, item: u64, parts: &[Part], room: usize) -> String {
    let notes: Vec<usize> = parts.iter().map(|part| longest_note(said, item, part) + 1).collect();
    let mut out = String::new();
    for (at, part) in parts.iter().enumerate() {
        // The room the notes of every part after this one would take is kept for them.
        let after: usize = notes[at + 1..].iter().sum();
        let room = room.saturating_sub(out.len() + after);
        match given(said, item, part, room) {
            Ok(text) => out.push_str(&text),
            Err(text) => {
                out.push_str(&text);
                for later in &parts[at + 1..] {
                    out.push_str(&said.cut(later.body().len(), &ask(item, later, 0)));
                    out.push('\n');
                }
                break;
            }
        }
    }
    out
}

/// What the whole view gives of a part in `room` bytes: all of it as the whole view gives it, or, where that does not
/// fit, as much as fits, with the note that says how to ask for the rest.
fn given(said: &Said<'_>, item: u64, part: &Part, room: usize) -> Result<String, String> {
    let size = part.body().len();
    // The note, a line of its own, and the end of the line it follows.
    let note = longest_note(said, item, part) + 2;
    let first = part.entries.len().saturating_sub(part.shown);
    let earlier = match first {
        0 => String::new(),
        _ => {
            let ask = ask(item, part, 0).to_string();
            format!(
                "{}\n",
                said.text("earlier", &[("count", &first.to_string()), ("ask", &ask)])
            )
        }
    };
    // Where not even its head fits beside the note, only the note is given.
    if part.head.len() + earlier.len() + note > room {
        return Err(format!("{}\n", said.cut(size, &ask(item, part, 0))));
    }
    let mut text = format!("{}{earlier}", part.head);
    for (at, entry) in part.entries.iter().enumerate().skip(first) {
        let offset = part.offset(at);
        let shortened = match part.each {
            Some(each) if entry.len() > each => {
                let taken = cut_at(entry, each);
                let cut = said.cut(entry.len() - taken, &ask(item, part, offset + taken));
                Some(format!("{}\n{cut}\n", entry[..taken].trim_end()))
            }
            _ => None,
        };
        // default: an entry not shortened is given as it is.
        let entry_given = shortened.as_deref().unwrap_or(entry);
        if text.len() + entry_given.len() + note <= room {
            text.push_str(entry_given);
            continue;
        }
        // The first entry given that does not fit is cut where it is given whole; one given shortened is asked from its
        // start.
        let taken = match (at == first, shortened.is_none()) {
            (true, true) => cut_at(entry, room.saturating_sub(text.len() + note)),
            _ => 0,
        };
        text.push_str(&entry[..taken]);
        if taken > 0 && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&said.cut(size - (offset + taken), &ask(item, part, offset + taken)));
        text.push('\n');
        return Err(text);
    }
    Ok(text)
}

/// Each part of the item's view, in order. Where the work's page cannot be worked out, the head and what the work does
/// now, which says why.
fn parts(driver: &Driver, levels: &Levels, said: &Said<'_>, kept: Kept<'_>, before: Option<u64>) -> Vec<Part> {
    let head = head(said, kept);
    let broken = |head: Part, error: Broken| {
        let now = Now::after_failed_read(driver, kept, error.clone());
        let refused = (!matches!(now, Now::Broken { .. })).then(|| said.text("refused", &[("why", &error.0)]));
        let now = said.doing_now(&Shown::Whole(kept), &now, None, false);
        let mut now = format!("{}\n", said.text("now", &[("now", &now)]));
        if let Some(refused) = refused {
            now.push_str(&refused);
            now.push('\n');
        }
        vec![head, Part::whole("now", now, Vec::new())]
    };
    let page = match WorkPage::of_at(driver, levels, kept, said.now, said.at_once(driver)) {
        Ok(page) => page,
        Err(fault) => return broken(head, fault),
    };
    if let Some(words) = page.history_failed {
        return broken(head, Broken(words));
    }
    // The latest of the item's record, the one the page and `wf-agents show` read a page at a time.
    let course = match course(driver, said, kept, &page, before) {
        Ok(course) => course,
        Err(fault) => return broken(head, fault),
    };
    let own = said.own(kept.item.project.as_deref());
    let notice = match merge_notice(said, kept) {
        Ok(notice) => notice,
        Err(fault) => return broken(head, fault),
    };
    let mut parts = vec![head, now(said, kept, &page, notice)];
    if !said.automatic || !own {
        parts.push(talk(said, kept, own));
    }
    parts.extend([
        card(said, kept, &page),
        blocks(said, kept, &page),
        dependencies(driver, said, &page),
        questions(said, kept, &page, own),
        course,
        pull(driver, said, kept, &page),
        runs(said, &page),
    ]);
    parts
}

/// The head: number, title, project, level, flow, tags, who added it and when; and, of an item of another project, that
/// its talk and remarks are not given.
fn head(said: &Said<'_>, kept: Kept<'_>) -> Part {
    let item = kept.item;
    let unknown = said.text("unknown", &[]);
    let tags = match item.tags.is_empty() {
        true => said.text("none", &[]),
        false => item.tags.join(", "),
    };
    // default: an item added before items had projects is said to be of none.
    let project = (item.project.clone()).unwrap_or_else(|| said.text("no_project", &[]));
    let named = said.text("named", &[("item", &item.number.to_string()), ("title", &item.title)]);
    let mut text = said.text(
        "head",
        &[
            ("named", &named),
            ("project", &project),
            // default: an item added before items had levels is at a level not known.
            ("level", item.level.as_deref().unwrap_or(&unknown)),
            ("flow", &kept.head.flow),
            ("tags", &tags),
            ("by", &said.actor(added_by(kept.work).as_ref())),
            ("at", &said.moment(item.added.0)),
        ],
    );
    text.push('\n');
    if !said.own(item.project.as_deref()) {
        text.push_str(&said.text("not_own", &[]));
        text.push('\n');
    }
    Part::whole("head", text, Vec::new())
}

/// The merge check said beside what the item's work does now, of an item of the asking project: in every view of it,
/// the one that comes by itself with a message too.
fn merge_notice(said: &Said<'_>, kept: Kept<'_>) -> Result<Option<String>, Broken> {
    if said.project.is_none() || !said.own(kept.item.project.as_deref()) {
        return Ok(None);
    }
    driver::conversation::merge_notice(kept).map_err(|why| Broken(why.to_string()))
}

/// What its work does now, and what it waits on the owner for.
fn now(said: &Said<'_>, kept: Kept<'_>, page: &WorkPage, notice: Option<String>) -> Part {
    let summary = &page.summary;
    let mut head = format!(
        "{}\n",
        said.text("now", &[("now", &said.doing(&Shown::Whole(kept), summary, false))])
    );
    if let Some(notice) = notice {
        head.push_str(&notice);
        head.push('\n');
    }
    let mut entries = Vec::new();
    if !summary.waits.is_empty() {
        entries.push(format!("{}\n", said.text("waits_on_owner", &[])));
        for wait in &summary.waits {
            entries.push(format!("{}\n", said.text("wait_line", &[("why", &wait.why)])));
        }
    }
    Part::whole("now", head, entries)
}

/// Who wrote a version of a block, by the rule a round is told it by: of a person's write, who where it was kept.
fn writer(said: &Said<'_>, kept: Kept<'_>, by: &Writer, at: u64) -> String {
    match by {
        Writer::Owner | Writer::Architect { .. } | Writer::Session { .. } | Writer::Unknown => {
            match actor_of(kept.work, Seq(at)) {
                Some(actor) => said.actor(Some(&actor)),
                None => said.text("actor_unknown", &[]),
            }
        }
        Writer::Outside => said.text("engine", &[]),
        Writer::Run { run, cell } => said.text("run_by", &[("cell", cell), ("run", &run.to_string())]),
    }
}

/// The card: each datum the item's flow shows on its card, in its order, its latest version, which the whole view cuts
/// at the bound of a datum.
fn card(said: &Said<'_>, kept: Kept<'_>, page: &WorkPage) -> Part {
    let mut entries = Vec::new();
    for name in page.outline.data() {
        let latest = (page.blocks.iter())
            .find(|block| block.name == name)
            .and_then(|block| block.versions.last());
        let Some(version) = latest else {
            entries.push(format!("{}\n", said.text("card_empty", &[("block", name)])));
            continue;
        };
        let content = crate::works::said_at(kept.work, &BlockId::from(name), Seq(version.at));
        let head = said.text(
            "datum",
            &[
                ("block", name),
                ("version", &version.number.to_string()),
                ("by", &writer(said, kept, &version.by, version.at)),
                ("at", &said.moment(version.time)),
            ],
        );
        // default: a version whose content the work does not hold is said as not known.
        let content = content.map_or_else(|| said.text("unknown", &[]), |content| content.trim_end().to_string());
        entries.push(format!("{head}\n{content}\n"));
    }
    Part {
        name: "card",
        head: format!("{}\n", said.text("card", &[])),
        entries: or_none(said, entries),
        shown: usize::MAX,
        each: Some(said.bounds.datum),
        before: None,
    }
}

/// The other blocks: name, how many versions, the latest's size, who wrote it and when.
fn blocks(said: &Said<'_>, kept: Kept<'_>, page: &WorkPage) -> Part {
    let entries = (page.blocks.iter())
        .filter(|block| !page.outline.data().any(|datum| datum == block.name))
        .filter_map(|block| {
            let latest = block.versions.last()?;
            // default: a version with no count cannot be read, which the line says by `unknown` and, after it, why.
            let chars = (latest.chars).map_or_else(|| said.text("unknown", &[]), |chars| chars.to_string());
            // default: a version that can be read has nothing to say after the line.
            let why = (latest.unreadable.as_ref()).map_or_else(String::new, |why| format!(" ({why})"));
            let line = said.text(
                "block_line",
                &[
                    ("block", &block.name),
                    ("versions", &block.count.to_string()),
                    ("chars", &chars),
                    ("by", &writer(said, kept, &latest.by, latest.at)),
                    ("at", &said.moment(latest.time)),
                ],
            );
            Some(format!("{line}{why}\n"))
        })
        .collect();
    Part::whole(
        "blocks",
        format!("{}\n", said.text("blocks", &[])),
        or_none(said, entries),
    )
}

/// The entries, or the one entry that says there are none.
fn or_none(said: &Said<'_>, entries: Vec<String>) -> Vec<String> {
    match entries.is_empty() {
        true => vec![format!("- {}\n", said.text("none", &[]))],
        false => entries,
    }
}

/// The items it depends on, then those that depend on it, one line each, other projects' marked.
fn dependencies(driver: &Driver, said: &Said<'_>, page: &WorkPage) -> Part {
    let line = |item: u64, main: bool, mark: &str| {
        let main = if main { said.text(mark, &[]) } else { String::new() };
        let named = said.item_named(driver, item);
        format!("{}\n", said.text("dependency", &[("named", &named), ("main", &main)]))
    };
    let on: Vec<String> = (page.dependencies.on.iter())
        .map(|on| line(on.item, on.main, "main_on"))
        .collect();
    let by: Vec<String> = (page.dependencies.by.iter())
        .map(|by| line(by.item, by.main, "main_by"))
        .collect();
    let mut entries = vec![format!("{}\n", said.text("depends_on", &[]))];
    entries.extend(or_none(said, on));
    entries.push(format!("{}\n", said.text("depended_on_by", &[])));
    entries.extend(or_none(said, by));
    Part::whole("dependencies", String::new(), entries)
}

/// The questions to the owner that stand to be answered: name, version, who asks, when, what, its options, the one it
/// recommends, and the architect's remark where the item is of the asking work's own project.
fn questions(said: &Said<'_>, kept: Kept<'_>, page: &WorkPage, own: bool) -> Part {
    let asked = decide::questions::questions(&kept.work.records);
    let entries = (page.questions.iter())
        .filter(|question| question.open())
        .map(|question| question_entry(said, kept, question, &asked, own))
        .collect();
    Part::whole(
        "questions",
        format!("{}\n", said.text("questions", &[])),
        or_none(said, entries),
    )
}

fn question_entry(
    said: &Said<'_>,
    kept: Kept<'_>,
    question: &QuestionPage,
    asked: &std::collections::BTreeMap<&str, decide::questions::Standing<'_>>,
    own: bool,
) -> String {
    let unknown = said.text("unknown", &[]);
    let at = (asked.get(question.name.as_str()))
        .and_then(|standing| kept.work.time_of(standing.latest.at))
        .map(|time| time.0);
    let waits = match question.waits {
        true => said.text("question_waits", &[]),
        false => String::new(),
    };
    let version = match question.version {
        Some(version) => version.to_string(),
        // A question of a cell with no questions of its own has a version not known.
        None => unknown.clone(),
    };
    let mut text = said.text(
        "question",
        &[
            ("name", &question.name),
            ("version", &version),
            ("cell", &question.cell),
            ("at", &said.moment_of(at)),
            ("waits", &waits),
            // default: only an open question is given, which asks something; one that did not is said as not known.
            ("ask", question.ask.as_deref().unwrap_or(&unknown)),
        ],
    );
    text.push('\n');
    for (number, option) in question.options.iter().enumerate() {
        let number = (number + 1).to_string();
        let line = said.text(
            "option",
            &[
                ("number", &number),
                ("does", &option.does),
                ("follows", &option.follows),
            ],
        );
        text.push_str(&line);
        text.push('\n');
    }
    if let Some(recommends) = question.recommends {
        text.push_str(&said.text("recommends", &[("number", &recommends.to_string())]));
        text.push('\n');
    }
    if own {
        for remark in [&question.reservation, &question.remark].into_iter().flatten() {
            text.push_str(&said.text("remark", &[("at", &said.moment(remark.at)), ("text", &remark.text)]));
            text.push('\n');
        }
    }
    text
}

/// A deliberate read shows both roles and the actual author in the asking work's project.
/// The whole view gives the latest entries, each cut at its bound.
fn talk(said: &Said<'_>, kept: Kept<'_>, own: bool) -> Part {
    if !own {
        return Part::whole("talk", format!("{}\n", said.text("not_own", &[])), Vec::new());
    }
    let talked = &kept.work.talked;
    let entries = (talked.iter())
        .map(|message| {
            let by = said.actor(kept.work.acted_for(message.at).map(|acted| &acted.by));
            let at = kept.work.time_of(message.at).map(|time| time.0);
            let words = match &message.question {
                Some(question) => &question.ask,
                None => &message.text,
            };
            let words = match work::talk::withdrawn(kept.work, message.n) {
                Some(reason) => said.text("withdrawn", &[("text", words.trim_end()), ("reason", reason)]),
                None => words.to_string(),
            };
            let text = said.text(
                "message",
                &[
                    ("n", &message.n.to_string()),
                    ("from", message.who.name()),
                    ("to", message.to.name()),
                    ("by", &by),
                    ("at", &said.moment_of(at)),
                    ("after", &message.after.to_string()),
                    ("text", words.trim_end()),
                ],
            );
            format!("{text}\n")
        })
        .collect();
    Part {
        name: "talk",
        head: format!("{}\n", said.text("talk", &[("count", &talked.len().to_string())])),
        entries,
        shown: said.bounds.talk,
        each: Some(said.bounds.message),
        before: None,
    }
}

/// The item's course: its record ([`crate::record`]), added, changed, and what a person did to its work (paused, let
/// on, written, cancelled, ended outside the engine, reopened, let go on), and besides, what the engine did of its own
/// that the architect judges an item by, which is no person's and so no entry of the record: each pause it made, and
/// its merge; each with when, who and why, in the order they happened. It holds a page of them: of those made before
/// the time asked, or of all, the latest, as many as the view gives, and every other made at the time of the oldest of
/// them, found by walking back over the record and the engine's pauses together, as a page of the record is read. It
/// counts them all, and says how many come before the page and the view that gives them.
fn course(
    driver: &Driver,
    said: &Said<'_>,
    kept: Kept<'_>,
    page: &WorkPage,
    before: Option<u64>,
) -> Result<Part, Broken> {
    let number = kept.head.number;
    let tally =
        (driver.tally(number)).ok_or_else(|| Broken(format!("the driver shows {number} and has no tally of it")))?;
    let record = Record::of(kept, tally)?;
    let pauses = &tally.detail().engine_pauses;
    let work = kept.work;
    // A merge by the engine is what the work does now, which its records end with.
    let merged = match &page.summary.now {
        crate::works::Now::Merged { time: Some(time) } if work.records.outside_merges.is_empty() => Some(*time),
        _ => None,
    };
    let Latest {
        found,
        engines,
        merged: merge_shown,
        oldest,
        earlier,
    } = latest(record.back(before), (pauses, merged), before, said.bounds.course);
    let part = record.worked_out(driver, &found, None)?;
    let person = |actor: &Option<work::Actor>| said.actor(actor.as_ref());
    let line = |at: u64, what: &str, by: &str, why: Option<&str>| {
        let line = said.text(
            "entry",
            &[
                ("at", &said.moment(at)),
                ("what", what),
                ("by", by),
                ("why", &said.why(why, false)),
            ],
        );
        format!("{line}\n")
    };
    // Each entry by its time, those of one time in the order they are found: the record's first, in its own order.
    let mut lines: Vec<(u64, String)> = Vec::new();
    for entry in part.in_order() {
        let (at, what, by, why) = match entry {
            Entry::Added(time) => (time, said.text("course_added", &[]), person(&part.first.by), None),
            Entry::Change(RecordChange { change, .. }) => (
                change.time,
                changed(said, &change.what),
                person(&change.by),
                change.why.as_deref(),
            ),
            Entry::Step(step) => {
                let (what, actor, why) = match step {
                    Step::Paused { actor, why, .. } => (said.text("course_paused", &[]), actor, why.as_deref()),
                    Step::OwnerWaitWithdrawn {
                        actor,
                        item_question: Some(message),
                        ..
                    } => (
                        said.text("course_owner_wait_replaced", &[("message", &message.to_string())]),
                        actor,
                        None,
                    ),
                    Step::OwnerWaitWithdrawn {
                        actor,
                        item_question: None,
                        ..
                    } => (said.text("course_owner_wait_withdrawn", &[]), actor, None),
                    Step::Resumed { actor, why, .. } => (said.text("course_resumed", &[]), actor, why.as_deref()),
                    Step::Wrote { block, actor, why, .. } => {
                        (said.text("course_wrote", &[("block", block)]), actor, why.as_deref())
                    }
                    Step::Cancelled { actor, why, .. } => (said.text("course_cancelled", &[]), actor, why.as_deref()),
                    Step::MergedOutside { actor, why, .. } => {
                        (said.text("course_merged_outside", &[]), actor, why.as_deref())
                    }
                    Step::Reopened { actor, why, .. } => (said.text("course_reopened", &[]), actor, Some(why.as_str())),
                    Step::ReleaseExchange {
                        actor,
                        sender,
                        recipient,
                        version,
                        why,
                        ..
                    } => (
                        said.text(
                            "course_release_exchange",
                            &[
                                ("sender", sender),
                                ("recipient", recipient),
                                ("version", &version.to_string()),
                            ],
                        ),
                        actor,
                        why.as_deref(),
                    ),
                    Step::LetGo { cell, actor, why, .. } => {
                        (said.text("course_let_go", &[("cell", cell)]), actor, why.as_deref())
                    }
                    Step::Session {
                        line,
                        why: crate::works::SessionWhy::Architect,
                        actor,
                        reason,
                        ..
                    } if said.tool.texts.contains_key("course_new_session") => (
                        said.text("course_new_session", &[("line", line)]),
                        actor,
                        reason.as_deref(),
                    ),
                    // The record holds requests made by people.
                    Step::Run(_) | Step::Session { .. } => continue,
                };
                (step.time(), what, person(actor), why)
            }
        };
        lines.push((at, line(at, &what, &by, why)));
    }
    let engine = said.text("engine", &[]);
    for &i in engines.iter().rev() {
        let (time, _, position) = pauses[i];
        let what = said.text("course_paused", &[]);
        let why = work.records.pauses[position].why.as_deref();
        lines.push((time, line(time, &what, &engine, why)));
    }
    if let Some(time) = merge_shown {
        let what = said.text("course_merged", &[]);
        lines.push((time, line(time, &what, &engine, None)));
    }
    lines.sort_by_key(|(at, _)| *at);
    let entries: Vec<String> = lines.into_iter().map(|(_, line)| line).collect();
    let count = record.count() + pauses.len() + usize::from(merged.is_some());
    let mut head = format!("{}\n", said.text("course", &[("count", &count.to_string())]));
    // What comes before the page, and the view that gives the page before it, read before the time of its oldest line.
    if let (Some(oldest), true) = (oldest, earlier > 0) {
        let ask = json!({ "item": kept.item.number.0, "part": "course", "before": oldest }).to_string();
        head.push_str(&said.text("earlier", &[("count", &earlier.to_string()), ("ask", &ask)]));
        head.push('\n');
    }
    // Every line the page holds is given: the page is bounded by the view's count and the lines of its oldest time.
    Ok(Part {
        name: "course",
        head,
        entries,
        shown: usize::MAX,
        each: None,
        before,
    })
}

/// A page of an item's course, the latest first: the record's entries a walk back over it found, the positions of the
/// engine's pauses among those given, and the merge by the engine, where they are among them; the time of the oldest
/// line, and how many lines come before the page.
struct Latest {
    found: Vec<(u64, Found)>,
    engines: Vec<usize>,
    merged: Option<u64>,
    oldest: Option<u64>,
    earlier: usize,
}

/// A page of the course, of the lines made before the time `before`, or of all: the latest `count` and every other line
/// made at the time of the oldest of them, so that no line falls between two pages. They are found by walking back over
/// the record from that time (`back`), the engine's pauses kept in the order of their times and the time of the merge
/// by the engine, where the work stands so (`merged`), together, the latest first: of one time, the merge, then the
/// engine's pauses, then the record's entries, the reverse of the order they are given in. Where the walk over the
/// pauses begins is found by halving; each line is read once, and none before the page.
fn latest(
    mut back: Walk<'_>,
    (pauses, merged): (&[(u64, Seq, usize)], Option<u64>),
    before: Option<u64>,
    count: usize,
) -> Latest {
    let (mut left, mut merged) = match before {
        Some(before) => (
            pauses.partition_point(|(time, ..)| *time < before),
            merged.filter(|time| *time < before),
        ),
        None => (pauses.len(), merged),
    };
    let mut latest = Latest {
        found: Vec::new(),
        engines: Vec::new(),
        merged: None,
        oldest: None,
        earlier: 0,
    };
    let mut taken = 0;
    loop {
        let heads = [
            back.peek().map(|time| (time, 0)),
            (left.checked_sub(1)).map(|i| (pauses[i].0, 1)),
            merged.map(|time| (time, 2)),
        ];
        let Some((time, which)) = heads.into_iter().flatten().max() else {
            break;
        };
        if taken >= count && latest.oldest != Some(time) {
            break;
        }
        match which {
            0 => latest.found.extend(back.next()),
            1 => {
                left -= 1;
                latest.engines.push(left);
            }
            _ => latest.merged = merged.take(),
        }
        latest.oldest = Some(time);
        taken += 1;
    }
    latest.earlier = back.before() + left + usize::from(merged.is_some());
    latest
}

/// What a change of the item did, as the course says it.
pub(super) fn changed(said: &Said<'_>, what: &ItemChanged) -> String {
    let item = |item: &u64| store::ItemNumber(*item).to_string();
    match what {
        ItemChanged::Title { title } => said.text("course_title", &[("title", title)]),
        ItemChanged::Level { level } => said.text("course_level", &[("level", level)]),
        ItemChanged::DependsOn { item: on } => said.text("course_depends_on", &[("item", &item(on))]),
        ItemChanged::NoLongerDependsOn { item: on } => said.text("course_no_longer", &[("item", &item(on))]),
        ItemChanged::Main { item: on } => said.text("course_main", &[("item", &item(on))]),
        ItemChanged::Tagged { tag } => said.text("course_tagged", &[("tag", tag)]),
        ItemChanged::Untagged { tag } => said.text("course_untagged", &[("tag", tag)]),
        ItemChanged::Continues { continues } => {
            let continues = match continues {
                Some(Continues::Branch { name }) => said.text("branch", &[("name", name)]),
                Some(Continues::Pull { number }) => said.text("pull", &[("number", &number.to_string())]),
                None => said.text("none", &[]),
            };
            said.text("course_continues", &[("continues", &continues)])
        }
        ItemChanged::Account { account: Some(pin) } => said.text(
            "course_account",
            &[("account", &pin.account), ("program", &pin.program)],
        ),
        ItemChanged::Account { account: None } => said.text("course_no_account", &[]),
        ItemChanged::HoldsBeforeMerge { holds: true } => said.text("course_holds", &[]),
        ItemChanged::HoldsBeforeMerge { holds: false } => said.text("course_holds_not", &[]),
        ItemChanged::QueueFirst { first: true } => said.text("course_queue_first", &[]),
        ItemChanged::QueueFirst { first: false } => said.text("course_queue_first_not", &[]),
        ItemChanged::RepairsMain { failure: Some(failure) } => {
            said.text("course_repairs_main", &[("failure", failure)])
        }
        ItemChanged::RepairsMain { failure: None } => said.text("course_repairs_main_not", &[]),
        ItemChanged::Hold { reason: Some(reason) } => said.text("course_hold", &[("reason", reason)]),
        ItemChanged::Hold { reason: None } => said.text("course_unhold", &[]),
        ItemChanged::Order {
            item: moved,
            before: Some(before),
            ..
        } => said.text(
            "course_order_before",
            &[("item", &item(moved)), ("before", &item(before))],
        ),
        ItemChanged::Order {
            item: moved,
            first: true,
            ..
        } => said.text("course_order_first", &[("item", &item(moved))]),
        ItemChanged::Order { item: moved, .. } => said.text("course_order_last", &[("item", &item(moved))]),
    }
}

/// Its pull request, and the files its work changed, which this view does not read.
fn pull(driver: &Driver, said: &Said<'_>, kept: Kept<'_>, page: &WorkPage) -> Part {
    let saved = page.summary.pull.as_ref();
    let say_pull = |key, number: u64, url: &str| said.text(key, &[("number", &number.to_string()), ("url", url)]);
    let mut lines = Vec::new();
    if let Some(host) = said
        .host
        .filter(|host| kept.item.project.as_deref() == Some(host.project.as_str()))
        && driver::changes::placed(kept.flow, kept.work)
    {
        match &host.pulls {
            Ok(Some(pulls)) => {
                let mut open: Vec<_> = pulls
                    .iter()
                    .filter(|pull| super::pulls::works_branch(driver, pull, kept.head.number))
                    .collect();
                open.sort_by_key(|pull| pull.number);
                lines.extend(open.iter().map(|pull| {
                    let draft = if pull.draft {
                        said.text("pull_draft", &[])
                    } else {
                        String::new()
                    };
                    said.text(
                        "pull_current",
                        &[
                            ("number", &pull.number.to_string()),
                            ("url", &pull.url),
                            ("draft", &draft),
                        ],
                    )
                }));
                if let Some(saved) = saved.filter(|saved| open.iter().all(|pull| pull.number != saved.number)) {
                    lines.push(say_pull("pull_previous", saved.number, &saved.url));
                }
            }
            Err(why) => {
                lines.push(said.text("pull_current_unknown", &[("why", why)]));
                if let Some(saved) = saved {
                    lines.push(say_pull("pull_previous", saved.number, &saved.url));
                }
            }
            Ok(None) => {}
        }
    }
    if lines.is_empty() {
        lines.push(match saved {
            Some(pull) => say_pull("pull_request", pull.number, &pull.url),
            None => said.text("no_pull", &[]),
        });
    }
    let files = said.text("files", &[]);
    Part::whole("pull", format!("{}\n{files}\n", lines.join("\n")), Vec::new())
}

/// Its runs, the earliest first, each with its cell, how it ended, the first line of why its last round failed, how
/// many rounds it had, how many of its rounds and calls went past the engine's lines, what it cost and how long its
/// rounds ran; the whole view gives the latest of them.
fn runs(said: &Said<'_>, page: &WorkPage) -> Part {
    let runs: Vec<&Run> = (page.steps.iter())
        .filter_map(|step| match step {
            Step::Run(run) => Some(run),
            _ => None,
        })
        .collect();
    let entries = runs.iter().map(|run| run_entry(said, run)).collect();
    Part {
        name: "runs",
        head: format!("{}\n", said.text("runs", &[("count", &runs.len().to_string())])),
        entries,
        shown: said.bounds.runs,
        each: None,
        before: None,
    }
}

fn run_entry(said: &Said<'_>, run: &Run) -> String {
    let end = match &run.end {
        None => said.text("run_open", &[]),
        Some(RunEnd::Finished { time, .. }) => said.text("run_finished", &[("at", &said.moment(*time))]),
        Some(RunEnd::Abandoned { time, why: None, .. }) => said.text("run_abandoned", &[("at", &said.moment(*time))]),
        Some(RunEnd::Abandoned {
            time, why: Some(why), ..
        }) => said.text("run_abandoned_why", &[("at", &said.moment(*time)), ("why", why)]),
    };
    let failed = match run.rounds.last().and_then(|round| round.back.as_ref()) {
        Some(Back::Failed { why, .. }) => {
            // default: a cause with no line is given as it is, empty.
            let first = why.lines().next().unwrap_or_default();
            said.text("run_failed", &[("why", first)])
        }
        _ => String::new(),
    };
    let past = |against: &Option<crate::works::Against>| against.is_some_and(|against| against.past);
    let rounds_past = (run.rounds.iter())
        .filter(|round| past(&round.judged.cost) || past(&round.judged.time))
        .count();
    let calls_past = (run.halts.iter())
        .filter(|halt| past(&halt.time) || past(&halt.size))
        .count();
    let past = match rounds_past + calls_past {
        0 => String::new(),
        _ => said.text(
            "run_past",
            &[("rounds", &rounds_past.to_string()), ("calls", &calls_past.to_string())],
        ),
    };
    let unpriced = match run.spent.unpriced {
        0 => String::new(),
        _ => said.text("unpriced", &[]),
    };
    let usd = format!("{:.4}{unpriced}", run.spent.usd_micros as f64 / 1e6);
    let line = said.text(
        "run",
        &[
            ("run", &run.run.to_string()),
            ("cell", &run.cell),
            ("end", &end),
            ("failed", &failed),
            ("rounds", &run.rounds.len().to_string()),
            ("past", &past),
            ("cost", &said.text("cost", &[("usd", &usd)])),
            ("time", &ago(run.spent.working_ms)),
        ],
    );
    format!("{line}\n")
}

#[cfg(test)]
mod tests {
    use driver::history::ByAPerson;
    use store::{Change, First, ItemNumber};
    use work::Time;

    use super::*;
    use crate::record::RECORD_READ;

    /// How many lines of the course the tests' view gives.
    const SHOWN: usize = 20;

    // Every page of an item's course, found by walking back from a time over its record, the engine's pauses and the
    // merge by the engine together, is the page cut from the whole course in the order it is given: of the lines before
    // that time, the latest, as many as the view gives, and every other line of the oldest one's time, the engine's
    // pauses among a person's entries and at their times; and the lines before it are counted. Each page visits its own
    // entries of the record and the two halvings that find where it begins, the latest page as many on a long record as
    // on a short one. Fails where the walk takes the latest of each apart, orders lines of one time otherwise than the
    // course gives them, leaves out or repeats a line at a page's edge, or reads the record whole.
    #[test]
    fn every_page_of_a_course_is_the_page_cut_from_its_whole_and_read_alone() {
        let pages = |n: u64, merge_at: usize| -> Vec<usize> {
            let first = First {
                title: "first".to_string(),
                level: None,
                project: None,
                depends_on: Vec::new(),
                tags: Vec::new(),
                continues: None,
            };
            let changes = (0..n)
                .map(|k| Change {
                    at: Time(k * 3_000 + 1),
                    what: store::ItemChange::Title(format!("title {k}")),
                    why: None,
                    by: None,
                })
                .collect();
            let item = store::Item::new(ItemNumber(1), Time(0), first, changes);
            let steps: Vec<(u64, Seq, ByAPerson)> = (0..n)
                .map(|k| (k * 3_000 + 2_000, Seq(2 * k + 1), ByAPerson::Wrote(k as usize)))
                .collect();
            // An engine's pause at the time of every other step, and one between the others; the merge at the time of
            // the step `merge_at`: the latest, or one in the middle, so that pages are read from a time before it too.
            let pauses: Vec<(u64, Seq, usize)> = (0..n)
                .map(|k| (k * 3_000 + 2_000 + (k % 2) * 500, Seq(2 * k + 2), k as usize))
                .collect();
            let merged = steps.get(merge_at).map(|(time, ..)| *time);
            // The whole course in the order it is given: by time, and of one time the record's entries in their order,
            // then the engine's pauses, then the merge.
            let mut record: Vec<(u64, Found)> = Walk::new(&item, &steps, None).collect();
            record.reverse();
            let mut whole: Vec<(u64, u8, usize)> = Vec::new();
            whole.extend((record.iter().enumerate()).map(|(i, (time, _))| (*time, 0, i)));
            whole.extend((pauses.iter().enumerate()).map(|(i, (time, ..))| (*time, 1, i)));
            whole.extend(merged.map(|time| (time, 2, 0)));
            whole.sort_by_key(|(time, ..)| *time);
            let mut visits = Vec::new();
            let mut before = None;
            loop {
                // The page cut from the whole: of the lines before the time, the latest and those of the oldest's time.
                let below = match before {
                    Some(before) => whole.partition_point(|(time, ..)| *time < before),
                    None => whole.len(),
                };
                let mut from = below.saturating_sub(SHOWN);
                if from < below {
                    let oldest = whole[from].0;
                    from = whole[..from].partition_point(|(time, ..)| *time < oldest);
                }
                let shown = &whole[from..below];
                let read = RECORD_READ.with(std::cell::Cell::get);
                let page = latest(Walk::new(&item, &steps, before), (&pauses, merged), before, SHOWN);
                let visited = RECORD_READ.with(std::cell::Cell::get) - read;
                let of = |kind: u8| -> Vec<usize> {
                    (shown.iter().rev())
                        .filter(|(_, k, _)| *k == kind)
                        .map(|(_, _, i)| *i)
                        .collect()
                };
                let want: Vec<(u64, Found)> = of(0).into_iter().map(|i| record[i]).collect();
                assert_eq!(
                    page.found, want,
                    "the record's entries of the page before {before:?} of {n}"
                );
                assert_eq!(
                    page.engines,
                    of(1),
                    "the engine's pauses of the page before {before:?} of {n}"
                );
                assert_eq!(
                    page.merged.is_some(),
                    !of(2).is_empty(),
                    "the merge on the page before {before:?}"
                );
                assert_eq!(page.earlier, from, "the lines before the page before {before:?} of {n}");
                assert_eq!(page.oldest, shown.first().map(|(time, ..)| *time));
                let halvings = if before.is_some() { 2 } else { 0 };
                assert_eq!(
                    visited,
                    page.found.len() + halvings,
                    "the page before {before:?} reads its own"
                );
                visits.push(visited);
                match (page.earlier, page.oldest) {
                    (0, _) | (_, None) => break,
                    (_, Some(oldest)) => before = Some(oldest),
                }
            }
            visits
        };
        let (short, long) = (pages(50, 49), pages(2_000, 1_999));
        assert_eq!(short[0], long[0], "the latest page");
        assert!(long.len() > 250, "{} pages", long.len());
        // With the merge at a middle step, the pages read from a time after it count it among the lines before them,
        // and those read from a time before it leave it out.
        let middle = pages(2_000, 1_000);
        assert!(middle.len() > 250, "{} pages", middle.len());
    }
}
