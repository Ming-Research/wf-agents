//! The asking project's observations available to take in, newest or oldest first, by tag when asked. Each entry
//! gives its number, title, tags, reporter, time and whole text. The list holds as many as asked, or as fit, and
//! continues from the first omitted number; a first entry that alone does not fit is cut, and says how to read the rest.
//! The detail of one observation, from any project, previews a long taking item's title. It marks omitted titles
//! and other fields when space runs short, or gives only a notice if the abbreviated heading and text cannot fit.
//! The text continues from the next byte when it needs another page.

use driver::Driver;
use serde_json::json;
use store::{Item, Observation, ObservationStatus, Selection};

use super::{Said, char_start, cut_at, shortened};

/// The order a list of the observations is given in, and where it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Order {
    /// The newest first, those numbered `to` or lower where that is named.
    Newest { to: Option<u64> },
    /// The oldest first, those numbered above `after` where that is named.
    Oldest { after: Option<u64> },
}

/// What the list of the observations gives, in at most `room` bytes: of the tag where one is named, in the order and
/// from the number the order says, at most `count` of them where that is named.
pub(super) fn list(
    driver: &Driver,
    said: &Said<'_>,
    (tag, order, count): (Option<&str>, Order, Option<usize>),
    room: usize,
) -> String {
    let project = said.project_name();
    let tagged = match tag {
        Some(tag) => said.text("tagged", &[("tag", tag)]),
        None => String::new(),
    };
    // The most entries the room can hold: each is at least its line, with no title, no tag and the shortest names. Of a
    // work of no project, the store selects by none, so every observation is read and those of no project are kept.
    let shortest = said.text(
        "observation_line",
        &[
            ("named", &said.observation(0, None)),
            ("tags", ""),
            ("by", ""),
            ("at", ""),
        ],
    );
    let selection = Selection {
        status: ObservationStatus::Open,
        tags: tag.into_iter().map(str::to_string).collect(),
        project: said.project.map(str::to_string),
        from: match order {
            Order::Newest { to } => to,
            Order::Oldest { .. } => None,
        },
        limit: said.project.map(|_| {
            let held = room / (shortest.len() + 1) + 1;
            // default: with no count asked, as many as the room can hold.
            count.map_or(held, |count| count.min(held))
        }),
        oldest: matches!(order, Order::Oldest { .. }),
        after: match order {
            Order::Newest { .. } => None,
            Order::Oldest { after } => after,
        },
    };
    let listing = match driver.observations(&selection) {
        Ok(listing) => listing,
        Err(fault) => {
            let why = service::store_fault_words(&fault);
            return said.text("observations_unread", &[("why", &why)]);
        }
    };
    let mut shown: Vec<&Observation> = (listing.shown.iter())
        .filter(|observation| observation.project.as_deref() == said.project)
        .collect();
    if shown.is_empty() {
        return said.text("observations_none", &[("project", &project), ("tag", &tagged)]);
    }
    // How many stand, and how many of them the order's start leaves; of a work of no project, those of none.
    let (standing, down) = match said.project {
        Some(_) => (listing.matching, listing.down),
        None => (shown.len(), shown.len()),
    };
    if let Some(count) = count {
        shown.truncate(count);
    }
    let first = said.text(
        match order {
            Order::Newest { .. } => "newest_first",
            Order::Oldest { .. } => "oldest_first",
        },
        &[],
    );
    let head = said.text(
        "observations_head",
        &[
            ("project", &project),
            ("tag", &tagged),
            ("first", &first),
            ("count", &standing.to_string()),
        ],
    );
    // The note after the first `given` entries: how many the order's start leaves past them, those the store did not
    // give past its limit among them, and the view that gives them. It starts after the last given, whichever way the
    // list runs, and asks for what is left of the count, or for as many again once the count is met.
    let rest = |given: usize| {
        if given >= down {
            return None;
        }
        let last = given.checked_sub(1).and_then(|last| shown.get(last));
        let first_left = shown.get(given);
        let mut ask = match order {
            Order::Newest { .. } => {
                let to = first_left.map(|left| left.number);
                // default: past the last shown, the rest is numbered under it.
                let to = to.or(last.map(|last| last.number.saturating_sub(1)));
                json!({ "observations": 0, "to": to })
            }
            Order::Oldest { after } => {
                let after = last.map(|last| last.number).or(after);
                // default: with nothing given and no start named, the rest is every one.
                json!({ "observations": 0, "oldest": true, "after": after.unwrap_or(0) })
            }
        };
        if let Some(tag) = tag {
            ask["tag"] = json!(tag);
        }
        if let Some(count) = count {
            let left = count.saturating_sub(given);
            ask["count"] = json!(if left == 0 { count } else { left });
        }
        let left = (down - given).to_string();
        Some(said.text("observations_cut", &[("count", &left), ("ask", &ask.to_string())]))
    };
    // default: with nothing left past the entries given, no note takes room.
    let note_room = |given: usize| rest(given).map_or(0, |note| note.len() + 1);
    let mut out = format!("{head}\n");
    let mut given = 0;
    for observation in &shown {
        let entry = entry(said, observation);
        if out.len() + entry.len() + 1 + note_room(given + 1) > room {
            break;
        }
        out.push_str(&entry);
        out.push('\n');
        given += 1;
    }
    if given == 0
        && let Some(first) = shown.first()
    {
        let room = room.saturating_sub(out.len() + note_room(1) + 1);
        out.push_str(&cut_entry(said, first, room));
        out.push('\n');
        given = 1;
    }
    if let Some(note) = rest(given) {
        out.push_str(&note);
        out.push('\n');
    }
    out
}

/// The entry of an observation that alone does not fit the list, in at most `room` bytes: as much of its text as fits
/// after its line, and the view that gives the rest. A title too long for a line of a list is shortened.
fn cut_entry(said: &Said<'_>, observation: &Observation, room: usize) -> String {
    let title = (observation.title.as_deref()).map(|title| shortened(title, said.bounds.line_chars));
    let line = line(said, observation, title.as_deref());
    let text = observation.text.as_str();
    // With its title shortened, the whole text may fit: then nothing is left to ask for.
    let whole = format!("{line}{}", indented(said, text));
    if whole.len() <= room {
        return whole;
    }
    let ask = |from: usize| json!({ "observations": observation.number, "from": from });
    let note = said.cut(text.len(), &ask(text.len())).len() + 1;
    let room = room.saturating_sub(line.len() + note);
    let mut taken = cut_at(text, room);
    loop {
        let body = indented(said, &text[..taken]);
        if body.len() <= room || taken == 0 {
            let body = if body.len() <= room { body } else { String::new() };
            return format!("{line}{body}\n{}", said.cut(text.len() - taken, &ask(taken)));
        }
        // The indent of each line takes room of its own, so the text taken shrinks by what did not fit.
        taken = cut_at(text, taken.saturating_sub(body.len() - room));
    }
}

/// Who reported an observation: the run whose return carried it, or the project that reported it.
fn reported(said: &Said<'_>, observation: &Observation) -> String {
    match (&observation.round, &observation.reported_by) {
        (Some(round), _) => said.text(
            "reported_run",
            &[
                ("cell", &round.cell),
                ("work", &round.work.to_string()),
                ("run", &round.run.0.to_string()),
            ],
        ),
        (None, Some(project)) => said.text("reported_project", &[("project", project)]),
        (None, None) => said.text("unknown", &[]),
    }
}

/// An observation's entry in the list: its line, then its whole text.
fn entry(said: &Said<'_>, observation: &Observation) -> String {
    let line = line(said, observation, observation.title.as_deref());
    format!("{line}{}", indented(said, &observation.text))
}

/// The line an observation's entry begins with, under this title.
fn line(said: &Said<'_>, observation: &Observation, title: Option<&str>) -> String {
    said.text(
        "observation_line",
        &[
            ("named", &said.observation(observation.number, title)),
            ("tags", &said.tags(&observation.tags)),
            ("by", &reported(said, observation)),
            ("at", &said.moment(observation.kept.0)),
        ],
    )
}

/// A text as the lines of an entry, each after a line's end.
fn indented(said: &Said<'_>, text: &str) -> String {
    let mut indented = String::new();
    for line in text.trim_end().lines() {
        indented.push('\n');
        indented.push_str(&said.text("text_line", &[("line", line)]));
    }
    indented
}

/// What the view of one observation gives, in at most `room` bytes: its head and its text from the byte `from` on.
pub(super) fn one(
    driver: &Driver,
    said: &Said<'_>,
    (number, from): (u64, usize),
    (room, alone): (usize, impl FnOnce() -> usize),
) -> String {
    let selection = Selection {
        from: Some(number),
        limit: Some(1),
        ..Selection::everything()
    };
    let observation = match driver.observations(&selection) {
        Ok(listing) => listing
            .shown
            .into_iter()
            .find(|observation| observation.number == number),
        Err(fault) => {
            let why = service::store_fault_words(&fault);
            return said.text("observations_unread", &[("why", &why)]);
        }
    };
    let Some(observation) = observation else {
        let named = said.observation(number, None);
        let why = said.text("no_observation", &[("observation", &named)]);
        return said.text("refused", &[("why", &why)]);
    };
    let item = observation
        .taken_in_by
        .and_then(|number| driver.works().find(|kept| kept.item.number == number))
        .map(|kept| kept.item);
    let heading = Heading {
        said,
        observation: &observation,
        item,
    };
    let text = observation.text.as_str();
    let past_end = (from >= text.len() && from > 0).then(|| {
        said.text(
            "past_end",
            &[("from", &from.to_string()), ("size", &text.len().to_string())],
        )
    });
    let from = char_start(text, from);
    let rest = &text[from..];
    let ask = |from: usize| json!({ "observations": number, "from": from });
    // Reserve space for either the whole body or one full character, two line breaks and the longest cut note.
    let note = said.cut(text.len(), &ask(text.len())).len() + 2;
    let whole_tail = match &past_end {
        Some(message) => message.len() + 1,
        None => rest.len() + 1,
    };
    let tail = match (&past_end, rest.chars().next()) {
        (None, Some(first)) => whole_tail.min(note + first.len_utf8()),
        _ => whole_tail,
    };
    let heading_room = |room: usize| (room.saturating_sub(tail), room.saturating_sub(whole_tail));
    let head = match heading.full(heading_room(room)) {
        Some(head) => head,
        None => {
            let alone = alone();
            let notice = if alone > room && heading.full(heading_room(alone)).is_some() {
                said.text("left_alone", &[("count", "1"), ("bytes", &room.to_string())])
            } else {
                said.text("left_bound", &[("count", "1"), ("bytes", &alone.to_string())])
            };
            let head = heading.write(heading.item_without_title().as_deref(), true);
            if head.len() + notice.len() + 1 > room.saturating_sub(tail) {
                return notice[..cut_at(&notice, room)].to_string();
            }
            format!("{head}\n{notice}")
        }
    };
    if let Some(message) = past_end {
        return format!("{head}\n{message}");
    }
    if head.len() + 1 + rest.len() <= room {
        return format!("{head}\n{rest}");
    }
    let taken = cut_at(rest, room - head.len() - note);
    let cut = said.cut(rest.len() - taken, &ask(from + taken));
    format!("{head}\n{}\n{cut}", &rest[..taken])
}

/// An observation heading with its current or former taking item.
struct Heading<'a, 'view> {
    said: &'a Said<'view>,
    observation: &'a Observation,
    item: Option<&'a Item>,
}

impl Heading<'_, '_> {
    /// Mark an omitted title, or say when the title is unknown.
    fn item_without_title(&self) -> Option<String> {
        self.observation.taken_in_by.map(|number| {
            let title = match self.item {
                Some(_) => "…".to_string(),
                None => self.said.text("unknown", &[]),
            };
            self.said
                .text("named", &[("item", &number.to_string()), ("title", &title)])
        })
    }

    /// The heading with all observation fields. On a page of text, preview a long taking title so it does not take
    /// up the room again on each continuation.
    fn full(&self, (room, whole): (usize, usize)) -> Option<String> {
        let named = match self.item {
            Some(item) => Some(self.said.named(item.number.0, &item.title, item.project.as_deref())),
            None => self.item_without_title(),
        };
        let head = self.write(named.as_deref(), false);
        let short_title = self
            .item
            .is_none_or(|item| item.title.chars().nth(self.said.bounds.line_chars).is_none());
        if head.len() <= whole || (head.len() <= room && short_title) {
            return Some(head);
        }
        let item = self.item?;
        let empty = self.said.named(item.number.0, "", item.project.as_deref());
        let space = room.checked_sub(self.write(Some(&empty), false).len())?;
        let mut title = shortened(&item.title, self.said.bounds.line_chars);
        if title.len() > space {
            title.truncate(char_start(&title, space.checked_sub('…'.len_utf8())?));
            title.push('…');
        }
        if title == "…" && item.title != "…" {
            return None;
        }
        let named = self.said.named(item.number.0, &title, item.project.as_deref());
        let head = self.write(Some(&named), false);
        (head.len() <= room).then_some(head)
    }

    /// A heading with the given item label and, when abbreviated, ellipses for omitted observation fields.
    fn write(&self, taking_item: Option<&str>, abbreviated: bool) -> String {
        let said = self.said;
        let observation = self.observation;
        let taken = match taking_item {
            Some(named) => {
                let taken = said.text("taken_in", &[("named", named)]);
                if observation.handled {
                    taken
                } else {
                    let current = said.text("not_taken_in", &[]);
                    let cancelled = said.text("course_cancelled", &[]);
                    format!("{current} ({taken}, {cancelled})")
                }
            }
            None => said.text("not_taken_in", &[]),
        };
        let (title, project, tags, by, at) = if abbreviated {
            (
                observation.title.as_ref().map(|_| "…"),
                "…".to_string(),
                "…".to_string(),
                "…".to_string(),
                "…".to_string(),
            )
        } else {
            let project = match &observation.project {
                Some(project) => project.clone(),
                None => said.text("no_project", &[]),
            };
            (
                observation.title.as_deref(),
                project,
                said.tags(&observation.tags),
                reported(said, observation),
                said.moment(observation.kept.0),
            )
        };
        said.text(
            "observation_head",
            &[
                ("named", &said.observation(observation.number, title)),
                ("project", &project),
                ("tags", &tags),
                ("by", &by),
                ("at", &at),
                ("taken", &taken),
                ("bytes", &observation.text.len().to_string()),
            ],
        )
    }
}
