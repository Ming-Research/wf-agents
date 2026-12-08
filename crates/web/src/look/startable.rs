//! The view of the asking work's project's items that could be let on now, as the planner's candidates are found
//! ([`crate::plan::startable`]), in the order of the architect's rules (`flow/agents/rules/architect.md`, section 9) as
//! far as the engine knows it: those the most items not paused wait for first, then the earliest added. The order the
//! owner gave is kept in the architect's policy, and which item mends a red main no record says, so the view says it
//! knows neither, and says whether main is red. Then the project's slots and how many are free, and each work going on
//! with what it does now; the files each changed the engine has only from git, which this view does not start, and says
//! so.

use driver::Driver;
use service::Levels;
use store::WorkNumber;

use super::{Said, ago, fit};
use crate::plan::{self, Standing};
use crate::works::{EveryWork, Item};

/// What the view of the items that could be let on now gives, in at most `room` bytes.
pub(super) fn view(driver: &Driver, levels: &Levels, said: &Said<'_>, room: usize) -> String {
    let project = said.project_name();
    let unknown = said.text("unknown", &[]);
    let (found, waiting) = plan::startable(driver, said.project);
    let mut lines: Vec<String> = Vec::new();
    for startable in &found {
        let row = &startable.row;
        let kept = driver.works().find(|kept| kept.item.number.0 == row.item);
        let (age, why) = match kept {
            Some(kept) => {
                let why = decide::pause(&kept.work.records).and_then(|pause| pause.why.clone());
                (ago(said.now.0.saturating_sub(kept.item.added.0)), why)
            }
            // Every row is of an item the driver holds, as the rows were read from it; one it does not hold would be
            // of an age not known.
            None => (unknown.clone(), None),
        };
        // default: an item added before items had levels is at a level not known.
        let level = row.level.as_deref().unwrap_or(&unknown);
        lines.push(said.text(
            "startable_line",
            &[
                ("named", &said.named(row.item, &row.title, row.project.as_deref())),
                ("level", level),
                ("waiting", &startable.waited_by.to_string()),
                ("ago", &age),
                ("why", &said.reason(why.as_deref())),
            ],
        ));
    }
    let head = match found.len() {
        0 => said.text("startable_none", &[("project", &project)]),
        count => said.text(
            "startable_head",
            &[("project", &project), ("count", &count.to_string())],
        ),
    };
    if waiting > 0 {
        lines.push(said.text("startable_waiting", &[("count", &waiting.to_string())]));
    }
    let red = (driver.red_main().into_iter()).find(|red| Some(red.project.as_str()) == said.project);
    if let Some(red) = red {
        lines.push(said.text("red", &[("project", &project), ("since", &said.moment(red.since.0))]));
    }
    let slots = said.project.and_then(|name| driver.slots().remove(name));
    lines.push(match slots {
        Some(slots) => said.text(
            "slots",
            &[
                ("project", &project),
                ("slots", &slots.slots.to_string()),
                ("free", &slots.slots.saturating_sub(slots.taken).to_string()),
            ],
        ),
        None => said.text("slots_unknown", &[("project", &project)]),
    });
    lines.extend(going(driver, levels, said));
    fit(&head, &lines, room, |at| {
        said.text("left", &[("count", &(lines.len() - at).to_string())])
    })
}

/// The works of the project's items that go on, neither ended nor paused, each with what it does now, but those of
/// items that only deliver, which run no agent and take no slot; then that the files each changed are not known here.
fn going(driver: &Driver, levels: &Levels, said: &Said<'_>) -> Vec<String> {
    let every = EveryWork::of(driver);
    let mut lines = Vec::new();
    for kept in driver.works() {
        if kept.item.project.as_deref() != said.project || Standing::of(&kept) != Standing::Going {
            continue;
        }
        let item = Item::of(kept, driver, &every, levels, said.now);
        if item.work.delivers {
            continue;
        }
        let named = said.named(item.number, &item.title, item.project.as_deref());
        lines.push(said.text(
            "going_line",
            &[
                ("named", &named),
                ("work", &WorkNumber(item.work.number).to_string()),
                ("state", &said.doing(kept, &item.work, true)),
            ],
        ));
    }
    let head = said.text("going", &[("count", &lines.len().to_string())]);
    let files = said.text("going_files", &[]);
    std::iter::once(head).chain(lines).chain([files]).collect()
}
