//! The view of the project's items that have not ended, but its root, in the order its free slots go to them
//! ([`driver::Driver::project_order`]), each with how it stands: running, with what its work does now and whether it
//! holds a slot; waiting for the items it depends on; on hold, by its own hold or by the hold it has from the items that
//! depend on it, with the hold's reason; or outside the running scope. Then whether the project's main is red, and the
//! project's slots and how many are free.

use driver::{Driver, Kept, Ordered};
use service::Levels;
use store::standing::ItemStanding;

use super::{Said, fit};
use crate::ended::Shown;
use crate::works::{EveryWork, Item, stuck_now};

/// How an item stands, in the words of the tool's file: what its work does now and whether it holds a slot; that it
/// waits for the items it depends on; that it is on hold, by its own hold or by that of another item, with the hold's
/// reason; or that it is outside the running scope. The view of the project's order and the view of a layer say it so.
pub(super) fn standing(
    driver: &Driver,
    levels: &Levels,
    said: &Said<'_>,
    every: &EveryWork,
    (kept, ordered): (Kept<'_>, &Ordered),
) -> String {
    let item = Item::of(kept, driver, every, levels, said.now);
    let stuck_now = stuck_now(driver, every, kept);
    let stuck = stuck_now.is_some();
    let state = || match &stuck_now {
        Some(now) => said.doing_now(&Shown::Whole(kept), now, None, true),
        None => said.doing(&Shown::Whole(kept), &item.work, true),
    };
    let standing = match &ordered.standing {
        ItemStanding::OnHold(hold) if hold.from == kept.item.number => {
            said.text("order_held", &[("reason", &hold.reason)])
        }
        ItemStanding::OnHold(hold) => said.text(
            "order_held_from",
            &[("from", &hold.from.to_string()), ("reason", &hold.reason)],
        ),
        ItemStanding::Out => said.text("order_out", &[]),
        ItemStanding::Running if stuck => return said.text("order_stuck", &[("state", &state())]),
        ItemStanding::Running if ordered.waits => return said.text("order_waits", &[]),
        ItemStanding::Running => {
            let words = if ordered.slot { "order_slot" } else { "order_runs" };
            return said.text(words, &[("state", &state())]);
        }
    };
    match stuck {
        true => said.text("order_and_stuck", &[("standing", &standing), ("state", &state())]),
        false => standing,
    }
}

/// What the view of the project's order gives, in at most `room` bytes.
pub(super) fn view(driver: &Driver, levels: &Levels, said: &Said<'_>, room: usize) -> String {
    let project = said.project_name();
    let unknown = said.text("unknown", &[]);
    let every = EveryWork::with(driver, said.at_once(driver));
    // default: a work of no project has no order of a project to read.
    let found = said.project.map(|name| driver.project_order(name)).unwrap_or_default();
    let mut lines: Vec<String> = Vec::new();
    for ordered in &found {
        let Some(kept) = driver.work(ordered.work) else {
            continue;
        };
        let standing = standing(driver, levels, said, &every, (kept, ordered));
        let named = said.named(kept.item.number.0, &kept.item.title, kept.item.project.as_deref());
        // default: an item added before items had levels is at a level not known.
        let level = kept.item.level.as_deref().unwrap_or(&unknown);
        lines.push(said.text(
            "order_line",
            &[("named", &named), ("level", level), ("standing", &standing)],
        ));
    }
    let head = match found.len() {
        0 => said.text("order_none", &[("project", &project)]),
        count => said.text("order_head", &[("project", &project), ("count", &count.to_string())]),
    };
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
    fit(&head, &lines, room, |at| {
        said.text("left", &[("count", &(lines.len() - at).to_string())])
    })
}
