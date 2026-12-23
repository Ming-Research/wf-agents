//! The view of where a text is mentioned, ignoring case, one line each with the text on either side of the first
//! mention in that place: in the asking work's project, the titles of its items, the latest versions of the blocks
//! people write of them (their backgrounds), the reasons given for what was done to them, their talks, and the
//! project's observations; in another project, its items' titles and backgrounds alone, since talks and reasons are
//! given of the asking work's own project only. The items not ended unless every one is asked, and of the observations
//! those no item has taken in unless every one is. Past the view's room the lines are cut, and the total says how many
//! there are.

use driver::{Driver, Listed};
use store::{ObservationStatus, Selection};

use super::{Said, fit};
use crate::ended::{Shown, end_of};
use crate::plan::mention;

/// Where in an item a text was found, in the order the view gives them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Title,
    Block,
    Reason,
    Talk,
}

/// A place the text was found, and its line.
struct Hit {
    place: Place,
    item: u64,
    text: String,
}

/// What the search gives, in at most `room` bytes: of the asking work's project, or of the project named; of every item
/// where `ended` says.
pub(super) fn view(
    driver: &Driver,
    said: &Said<'_>,
    (text, ended, project): (&str, bool, Option<&str>),
    room: usize,
) -> String {
    let own = project.is_none_or(|project| Some(project) == said.project);
    let of: Option<&str> = if own { said.project } else { project };
    // default: a work of an item of no project searches the items of none.
    let name = of.map_or_else(|| said.text("no_project", &[]), str::to_string);
    let items: Vec<Listed<'_>> = (driver.works())
        .filter(|kept| kept.item.project.as_deref() == of)
        .collect();
    if !own && items.is_empty() {
        let why = said.text("no_project_named", &[("project", &name)]);
        return said.text("refused", &[("why", &why)]);
    }
    let needle = text.to_lowercase();
    let mut hits: Vec<Hit> = Vec::new();
    // Where a version or the observations could not be read, the line that says so follows the matches, and is none of
    // them.
    let mut unreadable: Vec<String> = Vec::new();
    for kept in items {
        if !ended && end_of(&kept).is_some() {
            continue;
        }
        // A work whose records cannot be read is said in place of the whole view.
        let Some(of) = Shown::of(driver, &kept) else {
            continue;
        };
        let mut found = Found {
            driver,
            said,
            needle: &needle,
            of,
            hits: &mut hits,
            unreadable: &mut unreadable,
        };
        found.item(own);
    }
    hits.sort_by_key(|hit| (hit.place, std::cmp::Reverse(hit.item)));
    let mut lines: Vec<String> = hits.into_iter().map(|hit| hit.text).collect();
    if own && let Some(project) = of {
        match observations(driver, said, &needle, (project, ended)) {
            Ok(found) => lines.extend(found),
            Err(line) => unreadable.push(line),
        }
    }
    let scope = match (own, ended) {
        (true, false) => "search_own",
        (true, true) => "search_own_all",
        (false, false) => "search_other",
        (false, true) => "search_other_all",
    };
    let scope = said.text(scope, &[("project", &name)]);
    let total = lines.len();
    let head = match total {
        0 => said.text("search_none", &[("text", text), ("scope", &scope)]),
        total => said.text(
            "search_head",
            &[("total", &total.to_string()), ("text", text), ("scope", &scope)],
        ),
    };
    lines.extend(unreadable);
    fit(&head, &lines, room, |at| {
        said.text("search_left", &[("count", &total.saturating_sub(at).to_string())])
    })
}

/// The hits of one item, as they are found.
struct Found<'a, 's> {
    driver: &'a Driver,
    said: &'a Said<'s>,
    needle: &'a str,
    of: Shown<'a>,
    hits: &'a mut Vec<Hit>,
    /// What could not be read, each in words: they follow the matches, and are none of them.
    unreadable: &'a mut Vec<String>,
}

impl Found<'_, '_> {
    /// Where in the item the text is: its title and its backgrounds, and of the asking work's own project its reasons
    /// and its talk.
    fn item(&mut self, own: bool) {
        let said = self.said;
        let (people, item) = (self.of.people(), self.of.item());
        self.place(Place::Title, said.text("field_title", &[]), &item.title);
        for (block, text) in &people.texts {
            match text.as_ref().map(work::Text::read).transpose() {
                Ok(Some(content)) => {
                    let field = said.text("field_block", &[("block", block.as_str())]);
                    self.place(Place::Block, field, &content);
                }
                Ok(None) => {}
                Err(why) => self.unreadable.push(why.to_string()),
            }
        }
        if !own {
            return;
        }
        // The reasons given: for each change of the item, but the one that says it was added under another, which the
        // engine writes; for each pause and letting on, each text a person wrote, each cancel, reopen and end as merged
        // outside the engine.
        let mut reasons: Vec<(Option<u64>, String)> = Vec::new();
        for change in item.changes() {
            if let Some(why) = &change.why
                && why != driver::ADDED_UNDER
            {
                reasons.push((Some(change.at.0), why.clone()));
            }
        }
        let done = (people.pauses.iter().map(|did| (did.time, &did.why)))
            .chain(people.wrote.iter().map(|did| (did.time, &did.why)))
            .chain(people.cancels.iter().map(|did| (did.time, &did.why)))
            .chain(people.reopens.iter().map(|did| (did.time, &did.why)))
            .chain(people.outside.iter().map(|did| (did.time, &did.why)));
        reasons.extend(done.filter_map(|(at, why)| Some((at, why.clone()?))));
        for (at, why) in reasons {
            let field = said.text("field_reason", &[("at", &said.moment_of(at))]);
            self.place(Place::Reason, field, &why);
        }
        let messages: Vec<(u64, String)> = match &self.of {
            Shown::Whole(kept) => (kept.work.talked.iter())
                .map(|message| (message.n, message.text.clone()))
                .collect(),
            Shown::Ended(..) if people.talked == 0 => Vec::new(),
            Shown::Ended(..) => match self.driver.talk_texts(item.number) {
                Ok(messages) => messages,
                Err(fault) => {
                    let why = service::store_fault_words(&fault);
                    self.unreadable
                        .push(format!("the talk of {} cannot be read: {why}", item.number));
                    Vec::new()
                }
            },
        };
        for (n, text) in messages {
            let field = said.text("field_talk", &[("n", &n.to_string())]);
            self.place(Place::Talk, field, &text);
        }
    }

    /// A hit where the text mentions the needle, as its line.
    fn place(&mut self, place: Place, field: String, text: &str) {
        let said = self.said;
        let Some((snippet, again)) = mention(text, self.needle, said.bounds.around) else {
            return;
        };
        let again = match again {
            0 => String::new(),
            count => said.text("again", &[("count", &count.to_string())]),
        };
        let item = self.of.item();
        let named = said.named(item.number.0, &item.title, item.project.as_deref());
        let text = said.text(
            "search_line",
            &[
                ("named", &named),
                ("field", &field),
                ("snippet", &snippet),
                ("again", &again),
            ],
        );
        self.hits.push(Hit {
            place,
            item: item.number.0,
            text,
        });
    }
}

/// The lines of the project's observations that mention the needle, in their titles or their texts, the newest first:
/// those no item has taken in, or every one where `ended` says; or the line that says they could not be read.
fn observations(
    driver: &Driver,
    said: &Said<'_>,
    needle: &str,
    (project, ended): (&str, bool),
) -> Result<Vec<String>, String> {
    let selection = Selection {
        status: if ended {
            ObservationStatus::Any
        } else {
            ObservationStatus::Open
        },
        project: Some(project.to_string()),
        ..Selection::default()
    };
    let listing = match driver.observations(&selection) {
        Ok(listing) => listing,
        Err(fault) => {
            let why = service::store_fault_words(&fault);
            return Err(said.text("observations_unread", &[("why", &why)]));
        }
    };
    let mut lines = Vec::new();
    for observation in &listing.shown {
        let named = said.observation(observation.number, observation.title.as_deref());
        let places = [
            ("field_title", observation.title.as_deref()),
            ("field_text", Some(observation.text.as_str())),
        ];
        for (field, text) in places {
            let Some((snippet, again)) = text.and_then(|text| mention(text, needle, said.bounds.around)) else {
                continue;
            };
            let again = match again {
                0 => String::new(),
                count => said.text("again", &[("count", &count.to_string())]),
            };
            let field = said.text(field, &[]);
            lines.push(said.text(
                "search_line",
                &[
                    ("named", &named),
                    ("field", &field),
                    ("snippet", &snippet),
                    ("again", &again),
                ],
            ));
        }
    }
    Ok(lines)
}
