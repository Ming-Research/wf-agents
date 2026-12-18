//! The view of what in the asking work's project waits on the owner, from the one list the page counts
//! ([`waiting_on_owner`]): each wait of the works of the project's items, by item, a question named with its version.

use driver::Driver;
use service::Levels;

use super::{Said, fit};
use crate::works::{Ends, EveryWork, Item, waiting_on_owner};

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
