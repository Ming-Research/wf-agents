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
use work::talk::Who;

use super::{Said, ago, char_start, cut_at};
use crate::record::{Entry, Record, RecordChange, RecordPart};
use crate::works::{
    Back, Broken, Continues, ItemChanged, QuestionPage, Run, RunEnd, Step, WorkPage, Writer, actor_of, added_by,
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
/// whole view gives only the latest `shown` of them, each cut at `each` bytes where that is given.
struct Part {
    name: &'static str,
    head: String,
    entries: Vec<String>,
    shown: usize,
    each: Option<usize>,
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

/// What the view of an item gives, in at most `room` bytes: the whole item, or one part of it from a byte on.
pub(super) fn view(
    driver: &Driver,
    levels: &Levels,
    said: &Said<'_>,
    (item, part): (u64, Option<(String, usize)>),
    room: usize,
) -> String {
    let Some(kept) = driver.works().find(|kept| kept.item.number.0 == item) else {
        let why = said.text("no_item", &[("item", &store::ItemNumber(item).to_string())]);
        return said.text("refused", &[("why", &why)]);
    };
    let parts = parts(driver, levels, said, kept);
    match part {
        None => whole(said, item, &parts, room),
        // A part the work's page could not be worked out for is given as the part of what it does now, which says why.
        Some((name, from)) => match parts.iter().find(|p| p.name == name) {
            Some(part) => one(said, item, part, from, room),
            // default: the part of what it does now is always made.
            None => match parts.iter().find(|p| p.name == "now") {
                Some(now) => one(said, item, now, 0, room),
                None => String::new(),
            },
        },
    }
}

/// The view that gives the part of the item from this byte on.
fn ask(item: u64, part: &str, from: usize) -> Value {
    json!({ "item": item, "part": part, "from": from })
}

/// The longest note that says the part is cut: as long as any note of it can be.
fn longest_note(said: &Said<'_>, item: u64, part: &Part) -> usize {
    let size = part.body().len();
    said.cut(size, &ask(item, part.name, size)).len()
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
    let cut = said.cut(rest.len() - taken, &ask(item, part.name, from + taken));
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
                    out.push_str(&said.cut(later.body().len(), &ask(item, later.name, 0)));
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
            let ask = ask(item, part.name, 0).to_string();
            format!(
                "{}\n",
                said.text("earlier", &[("count", &first.to_string()), ("ask", &ask)])
            )
        }
    };
    // Where not even its head fits beside the note, only the note is given.
    if part.head.len() + earlier.len() + note > room {
        return Err(format!("{}\n", said.cut(size, &ask(item, part.name, 0))));
    }
    let mut text = format!("{}{earlier}", part.head);
    for (at, entry) in part.entries.iter().enumerate().skip(first) {
        let offset = part.offset(at);
        let shortened = match part.each {
            Some(each) if entry.len() > each => {
                let taken = cut_at(entry, each);
                let cut = said.cut(entry.len() - taken, &ask(item, part.name, offset + taken));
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
        text.push_str(&said.cut(size - (offset + taken), &ask(item, part.name, offset + taken)));
        text.push('\n');
        return Err(text);
    }
    Ok(text)
}

/// Each part of the item's view, in order. Where the work's page cannot be worked out, the head and what the work does
/// now, which says why.
fn parts(driver: &Driver, levels: &Levels, said: &Said<'_>, kept: Kept<'_>) -> Vec<Part> {
    let head = head(said, kept);
    let broken = |head: Part, Broken(words): Broken| {
        let now = said.text("now_broken", &[("words", &words)]);
        let now = format!("{}\n", said.text("now", &[("now", &now)]));
        vec![head, Part::whole("now", now, Vec::new())]
    };
    let page = match WorkPage::of(driver, levels, kept.head.number, said.now) {
        Ok(Some(page)) => page,
        Ok(None) => return vec![head],
        Err(fault) => return broken(head, fault),
    };
    // The item's record whole, the one the page and `wf-agents show` read a page at a time.
    let number = kept.head.number;
    let record = (driver.versions_of(number))
        .ok_or_else(|| Broken(format!("the driver shows {number} and has no versions of it")))
        .and_then(|blocks| Record::of(kept, &blocks)?.whole(&blocks));
    let record = match record {
        Ok(record) => record,
        Err(fault) => return broken(head, fault),
    };
    let own = said.own(kept.item.project.as_deref());
    vec![
        head,
        now(said, kept, &page),
        talk(said, kept, own),
        card(said, kept, &page),
        blocks(said, kept, &page),
        dependencies(driver, said, &page),
        questions(said, kept, &page, own),
        course(said, kept, &page, &record),
        pull(said, &page),
        runs(said, &page),
    ]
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

/// What its work does now, and what it waits on the owner for.
fn now(said: &Said<'_>, kept: Kept<'_>, page: &WorkPage) -> Part {
    let summary = &page.summary;
    let head = format!("{}\n", said.text("now", &[("now", &said.doing(kept, summary, false))]));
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
        Writer::Owner => match actor_of(kept.work, Seq(at)) {
            Some(actor) => said.actor(Some(&actor)),
            None => said.text("person", &[]),
        },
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
        let content = kept.work.contents.get(&(BlockId::from(name), Seq(version.at)));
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
    }
}

/// The other blocks: name, how many versions, the latest's size, who wrote it and when.
fn blocks(said: &Said<'_>, kept: Kept<'_>, page: &WorkPage) -> Part {
    let entries = (page.blocks.iter())
        .filter(|block| !page.outline.data().any(|datum| datum == block.name))
        .filter_map(|block| {
            let latest = block.versions.last()?;
            let line = said.text(
                "block_line",
                &[
                    ("block", &block.name),
                    ("versions", &block.count.to_string()),
                    ("chars", &latest.chars.to_string()),
                    ("by", &writer(said, kept, &latest.by, latest.at)),
                    ("at", &said.moment(latest.time)),
                ],
            );
            Some(format!("{line}\n"))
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
    if own && let Some(remark) = &question.remark {
        text.push_str(&said.text("remark", &[("at", &said.moment(remark.at)), ("text", &remark.text)]));
        text.push('\n');
    }
    text
}

/// The talk between the owner and the architect, each message numbered, of an item of the asking work's own project:
/// the whole view gives the latest of them, each cut at its bound.
fn talk(said: &Said<'_>, kept: Kept<'_>, own: bool) -> Part {
    if !own {
        return Part::whole("talk", format!("{}\n", said.text("not_own", &[])), Vec::new());
    }
    let talked = &kept.work.talked;
    let entries = (talked.iter())
        .map(|message| {
            let by = match message.who {
                Who::Owner => said.text("owner", &[]),
                Who::Architect => said.text("architect_side", &[]),
            };
            let at = kept.work.time_of(message.at).map(|time| time.0);
            let text = said.text(
                "message",
                &[
                    ("n", &message.n.to_string()),
                    ("by", &by),
                    ("at", &said.moment_of(at)),
                    ("after", &message.after.to_string()),
                    ("text", message.text.trim_end()),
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
    }
}

/// The item's course: its record ([`crate::record`]), added, changed, and what a person did to its work (paused, let
/// on, written, cancelled, ended outside the engine, reopened, let go on), and besides, what the engine did of its own
/// that the architect judges an item by, which is no person's and so no entry of the record: each pause it made, and
/// its merge; each with when, who and why, in the order they happened. The whole view gives the latest of them.
fn course(said: &Said<'_>, kept: Kept<'_>, page: &WorkPage, record: &RecordPart) -> Part {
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
    let mut found: Vec<(u64, String)> = Vec::new();
    for entry in record.in_order() {
        let (at, what, by, why) = match entry {
            Entry::Added(time) => (time, said.text("course_added", &[]), person(&record.first.by), None),
            Entry::Change(RecordChange { change, .. }) => (
                change.time,
                changed(said, &change.what),
                person(&change.by),
                change.why.as_deref(),
            ),
            Entry::Step(step) => {
                let (what, actor, why) = match step {
                    Step::Paused { actor, why, .. } => (said.text("course_paused", &[]), actor, why.as_deref()),
                    Step::Resumed { actor, why, .. } => (said.text("course_resumed", &[]), actor, why.as_deref()),
                    Step::Wrote { block, actor, why, .. } => {
                        (said.text("course_wrote", &[("block", block)]), actor, why.as_deref())
                    }
                    Step::Cancelled { actor, why, .. } => (said.text("course_cancelled", &[]), actor, why.as_deref()),
                    Step::MergedOutside { actor, why, .. } => {
                        (said.text("course_merged_outside", &[]), actor, why.as_deref())
                    }
                    Step::Reopened { actor, why, .. } => (said.text("course_reopened", &[]), actor, Some(why.as_str())),
                    Step::LetGo { cell, actor, .. } => (said.text("course_let_go", &[("cell", cell)]), actor, None),
                    // The record holds what a person did, never a run or a session.
                    Step::Run(_) | Step::Session { .. } => continue,
                };
                (step.time(), what, person(actor), why)
            }
        };
        found.push((at, line(at, &what, &by, why)));
    }
    let engine = said.text("engine", &[]);
    let work = kept.work;
    let engines = (work.records.pauses.iter()).filter(|pause| pause.paused && pause.by == decide::Pauser::Engine);
    for pause in engines {
        // An entry whose time the records do not keep was kept before times were, and is no line of the course.
        let Some(time) = work.time_of(pause.at) else {
            continue;
        };
        let what = said.text("course_paused", &[]);
        found.push((time.0, line(time.0, &what, &engine, pause.why.as_deref())));
    }
    // A merge by the engine is what the work does now, which its records end with.
    if let crate::works::Now::Merged { time: Some(time) } = &page.summary.now
        && work.records.outside_merges.is_empty()
    {
        let what = said.text("course_merged", &[]);
        found.push((*time, line(*time, &what, &engine, None)));
    }
    found.sort_by_key(|(at, _)| *at);
    let entries: Vec<String> = found.into_iter().map(|(_, line)| line).collect();
    Part {
        name: "course",
        head: format!("{}\n", said.text("course", &[("count", &entries.len().to_string())])),
        entries,
        shown: said.bounds.course,
        each: None,
    }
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
    }
}

/// Its pull request, and the files its work changed, which this view does not read.
fn pull(said: &Said<'_>, page: &WorkPage) -> Part {
    let pull = match &page.summary.pull {
        Some(pull) => said.text(
            "pull_request",
            &[("number", &pull.number.to_string()), ("url", &pull.url)],
        ),
        None => said.text("no_pull", &[]),
    };
    let files = said.text("files", &[]);
    Part::whole("pull", format!("{pull}\n{files}\n"), Vec::new())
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
