//! The asking project's observations available to take in, newest or oldest first, by tag when asked. Each entry
//! gives its number, title, tags, reporter, time and first lines. The list continues from the first omitted number.
//! The detail of one observation, from any project, previews a long taking item's title. It marks omitted titles
//! and other fields when space runs short, or gives only a notice if the abbreviated heading and text cannot fit.
//! The text continues from the next byte when it needs another page.

use driver::Driver;
use serde_json::json;
use store::{Item, Observation, ObservationStatus, Selection};

use super::{Said, char_start, cut_at, fit, shortened};

/// The order a list of the observations is given in, and where it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Order {
    /// The newest first, those numbered `to` or lower where that is named.
    Newest { to: Option<u64> },
    /// The oldest first, those numbered above `after` where that is named.
    Oldest { after: Option<u64> },
}

/// What the list of the observations gives, in at most `room` bytes: of the tag where one is named, in the order and
/// from the number the order says.
pub(super) fn list(driver: &Driver, said: &Said<'_>, (tag, order): (Option<&str>, Order), room: usize) -> String {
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
        limit: said.project.map(|_| room / (shortest.len() + 1) + 1),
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
    let shown: Vec<&Observation> = (listing.shown.iter())
        .filter(|observation| observation.project.as_deref() == said.project)
        .collect();
    if shown.is_empty() {
        return said.text("observations_none", &[("project", &project), ("tag", &tagged)]);
    }
    // How many stand, and how many of them the order's start leaves; of a work of no project, those of none.
    let (count, down) = match said.project {
        Some(_) => (listing.matching, listing.down),
        None => (shown.len(), shown.len()),
    };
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
            ("count", &count.to_string()),
        ],
    );
    let entries: Vec<String> = shown.iter().map(|observation| entry(said, observation)).collect();
    fit(&head, &entries, room, |at| {
        // The entries the store did not give past its limit are counted with those the room left out.
        let left = down.saturating_sub(at);
        // The rest starts at the first left out, whichever way the list runs.
        let mut ask = match order {
            Order::Newest { .. } => json!({ "observations": 0, "to": shown[at].number }),
            Order::Oldest { .. } => {
                json!({ "observations": 0, "oldest": true, "after": shown[at].number.saturating_sub(1) })
            }
        };
        if let Some(tag) = tag {
            ask["tag"] = json!(tag);
        }
        said.text(
            "observations_cut",
            &[("count", &left.to_string()), ("ask", &ask.to_string())],
        )
    })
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

/// An observation's entry in the list: its line, then its first lines, each cut at the characters a line of a list
/// gives, and how many lines more there are.
fn entry(said: &Said<'_>, observation: &Observation) -> String {
    let line = said.text(
        "observation_line",
        &[
            (
                "named",
                &said.observation(observation.number, observation.title.as_deref()),
            ),
            ("tags", &said.tags(&observation.tags)),
            ("by", &reported(said, observation)),
            ("at", &said.moment(observation.kept.0)),
        ],
    );
    let lines: Vec<&str> = observation.text.trim_end().lines().collect();
    let mut entry = line;
    for text in lines.iter().take(said.bounds.lines) {
        entry.push('\n');
        let text = super::shortened(text, said.bounds.line_chars);
        entry.push_str(&said.text("text_line", &[("line", &text)]));
    }
    if lines.len() > said.bounds.lines {
        let more = (lines.len() - said.bounds.lines).to_string();
        let ask = json!({ "observations": observation.number }).to_string();
        entry.push('\n');
        entry.push_str(&said.text("more_lines", &[("count", &more), ("ask", &ask)]));
    }
    entry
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
