//! The views of the observations, as the store lists them for the owner's page ([`store::Observations::list`]): the
//! asking work's project's observations no item has taken in, the newest first or the oldest first, of one tag where
//! one is named, one entry each with its number, title, tags, who reported it and when, and the first lines of its text; past the view's
//! room the rest is asked from the number of the first left out. And one observation whole, of any project, its text
//! cut at the view's room and asked on from the byte it stopped at.

use driver::Driver;
use serde_json::json;
use store::{Observation, ObservationStatus, Selection};

use super::{Said, char_start, cut_at, fit};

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
pub(super) fn one(driver: &Driver, said: &Said<'_>, (number, from): (u64, usize), room: usize) -> String {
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
    let taken = match observation.taken_in_by {
        Some(item) => said.text("taken_in", &[("named", &said.item_named(driver, item.0))]),
        None => said.text("not_taken_in", &[]),
    };
    // default: an observation kept from an item kept before items had projects is of none.
    let project = (observation.project.clone()).unwrap_or_else(|| said.text("no_project", &[]));
    let text = observation.text.as_str();
    let head = said.text(
        "observation_head",
        &[
            (
                "named",
                &said.observation(observation.number, observation.title.as_deref()),
            ),
            ("project", &project),
            ("tags", &said.tags(&observation.tags)),
            ("by", &reported(said, &observation)),
            ("at", &said.moment(observation.kept.0)),
            ("taken", &taken),
            ("bytes", &text.len().to_string()),
        ],
    );
    if from > text.len() || (from == text.len() && from > 0) {
        let (from, size) = (from.to_string(), text.len().to_string());
        return format!("{head}\n{}", said.text("past_end", &[("from", &from), ("size", &size)]));
    }
    let from = char_start(text, from);
    let rest = &text[from..];
    if head.len() + 1 + rest.len() <= room {
        return format!("{head}\n{rest}");
    }
    let ask = |from: usize| json!({ "observations": number, "from": from });
    // The note, a line of its own, as long as any note of this text can be, and the end of the line it follows.
    let note = said.cut(text.len(), &ask(text.len())).len() + 2;
    let taken = cut_at(rest, room.saturating_sub(head.len() + 1 + note));
    let cut = said.cut(rest.len() - taken, &ask(from + taken));
    format!("{head}\n{}\n{cut}", &rest[..taken])
}
