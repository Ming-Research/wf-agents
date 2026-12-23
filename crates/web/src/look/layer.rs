//! The view of the items one item depends on, in their order ([`driver::Driver::layer`]): the layer an architect puts
//! in its order with `order_layer`. Each that has not ended has its place in the order, its flow, its level and how it
//! stands, as the view of the project's order says it ([`super::order::standing`]); each that has ended follows, with
//! no place, since it counts for nothing in the order. An item of another project, which an item may depend on, is
//! named with its project.

use decide::End;
use driver::{Driver, Layered};
use service::Levels;
use store::ItemNumber;

use super::order::standing;
use super::{Said, fit};
use crate::works::EveryWork;

/// What the view of the layer of the item of this number gives, in at most `room` bytes: where the number is 0, the
/// layer of the project's root. The item is one of the asking work's project.
pub(super) fn view(driver: &Driver, levels: &Levels, said: &Said<'_>, parent: u64, room: usize) -> String {
    let project = said.project_name();
    let asked = match parent {
        0 => root(driver, said),
        number => Some(ItemNumber(number)),
    };
    let found = asked
        .and_then(|parent| driver.layer(parent).map(|layer| (parent, layer)))
        .filter(|(_, layer)| layer.project.as_deref() == said.project);
    let Some((parent, layer)) = found else {
        let named = match parent {
            0 => said.text("layer_root", &[("project", &project)]),
            number => said.item_named(driver, number),
        };
        return said.text("layer_unknown", &[("parent", &named), ("project", &project)]);
    };
    let named_parent = said.item_named(driver, parent.0);
    let unknown = said.text("unknown", &[]);
    let every = EveryWork::with(driver, said.at_once(driver));
    let mut lines: Vec<String> = Vec::new();
    let mut going = 0;
    for row in &layer.items {
        let work = match row {
            Layered::Going { ordered, .. } => ordered.work,
            Layered::Ended { work, .. } => *work,
        };
        let Some(kept) = driver.work_listed(work) else {
            continue;
        };
        let named = said.named(kept.item.number.0, &kept.item.title, kept.item.project.as_deref());
        // default: an item added before items had levels is at a level not known.
        let level = kept.item.level.as_deref().unwrap_or(&unknown);
        let flow = kept.head.flow.as_str();
        lines.push(match row {
            Layered::Going { place, ordered } => {
                // The driver holds a work that has not ended whole.
                let Some(kept) = kept.kept else {
                    continue;
                };
                going += 1;
                let standing = standing(driver, levels, said, &every, (kept, ordered));
                said.text(
                    "layer_line",
                    &[
                        ("place", &place.to_string()),
                        ("named", &named),
                        ("flow", flow),
                        ("level", level),
                        ("standing", &standing),
                    ],
                )
            }
            Layered::Ended { end, .. } => {
                let end = match end {
                    End::Completed => said.text("layer_completed", &[]),
                    End::Cancelled => said.text("layer_cancelled", &[]),
                    End::Merged | End::MergedOutside => said.text("layer_merged", &[]),
                };
                said.text(
                    "layer_ended",
                    &[("named", &named), ("flow", flow), ("level", level), ("end", &end)],
                )
            }
        });
    }
    let head = match lines.len() {
        0 => said.text("layer_none", &[("parent", &named_parent)]),
        _ => said.text(
            "layer_head",
            &[("parent", &named_parent), ("count", &going.to_string())],
        ),
    };
    fit(&head, &lines, room, |at| {
        said.text("left", &[("count", &(lines.len() - at).to_string())])
    })
}

/// The root of the asking work's project, none where the work is of none or the project has none.
fn root(driver: &Driver, said: &Said<'_>) -> Option<ItemNumber> {
    said.project?;
    (driver.roots().into_iter()).find(|root| {
        driver
            .layer(*root)
            .is_some_and(|layer| layer.project.as_deref() == said.project)
    })
}
