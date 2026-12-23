//! The view of the tree of items ([`crate::tree`]): the asking work's project's tree from its top, or the tree under an
//! item, one line an item, indented by its depth. A line drawn whole says what its work does now, how long nothing has
//! happened to it, the items that ended under it, what an item that delivers has delivered, and a mark where its rounds
//! or calls went past the engine's lines; a pointer says where the item is drawn whole. Past the view's room, the
//! deepest levels are folded, each item whose items under it are folded saying how to ask for the tree under it.

use std::collections::BTreeMap;

use driver::Driver;
use serde_json::json;
use service::Levels;
use store::WorkNumber;

use super::{Said, ago};
use crate::ended::Shown;
use crate::tree::{self, Listed, Node, Standing};
use crate::works::{EveryWork, Item, State};

/// A line of the tree as it is written, with what folding it reads.
struct Line {
    depth: usize,
    text: String,
    /// The item it is of.
    item: u64,
    /// How many items are drawn under it, at every depth.
    under: usize,
}

/// What the lines of the tree read of every item, worked out once for the view.
struct Read<'a> {
    driver: &'a Driver,
    levels: &'a Levels,
    said: &'a Said<'a>,
    listed: BTreeMap<u64, &'a Listed>,
    /// The works of the items, by the items' numbers.
    works: BTreeMap<u64, driver::Listed<'a>>,
    every: EveryWork<'a>,
    /// How many of each work's rounds and calls went past the engine's lines.
    past: BTreeMap<WorkNumber, usize>,
    /// Each item worked out for a line, as the page works it out.
    items: BTreeMap<u64, Item>,
}

/// What the view of the tree gives, in at most `room` bytes.
pub(super) fn view(driver: &Driver, levels: &Levels, said: &Said<'_>, under: Option<u64>, room: usize) -> String {
    let listed = tree::listed(driver);
    let (head, nodes) = match under {
        None => {
            let nodes = tree::tops(&listed, said.project);
            let project = match said.project {
                Some(project) => project.to_string(),
                // A work of an item of no project reads the tree of the items of none.
                None => said.text("no_project", &[]),
            };
            if nodes.is_empty() {
                return said.text("tree_empty", &[("project", &project)]);
            }
            let count = drawn_open(&nodes, &listed).to_string();
            (
                said.text("tree_all", &[("project", &project), ("count", &count)]),
                nodes,
            )
        }
        Some(item) => match tree::under(&listed, item) {
            None => {
                let why = said.text("no_item", &[("item", &store::ItemNumber(item).to_string())]);
                return said.text("refused", &[("why", &why)]);
            }
            Some(node) => {
                let nodes = vec![node];
                let count = drawn_open(&nodes, &listed).to_string();
                let named = said.item_named(driver, item);
                (said.text("tree_under", &[("named", &named), ("count", &count)]), nodes)
            }
        },
    };
    let mut read = Read::of(driver, levels, said, &listed);
    let mut lines = Vec::new();
    for node in &nodes {
        read.lines(node, 0, &mut lines);
    }
    fitted(said, &head, &lines, room)
}

/// How many items not ended the tree draws whole.
fn drawn_open(nodes: &[Node], listed: &[Listed]) -> usize {
    let open = |item: u64| (listed.iter()).any(|l| l.item == item && l.standing == Standing::Open);
    (nodes.iter())
        .map(|node| match node.pointer {
            true => 0,
            false => usize::from(open(node.item)) + drawn_open(&node.children, listed),
        })
        .sum()
}

impl<'a> Read<'a> {
    fn of(driver: &'a Driver, levels: &'a Levels, said: &'a Said<'a>, listed: &'a [Listed]) -> Read<'a> {
        let judged = driver.judged(None, said.now);
        let mut past: BTreeMap<WorkNumber, usize> = BTreeMap::new();
        for ((work, _, _), round) in &judged.rounds {
            let went = |against: &Option<driver::judged::Against>| against.as_ref().is_some_and(|a| a.past());
            if went(&round.cost) || went(&round.time) {
                *past.entry(*work).or_default() += 1;
            }
        }
        for ((work, _), call) in &judged.calls {
            let went = |against: &Option<driver::judged::Against>| against.as_ref().is_some_and(|a| a.past());
            if went(&call.time) || went(&call.size) {
                *past.entry(*work).or_default() += 1;
            }
        }
        Read {
            driver,
            levels,
            said,
            listed: listed.iter().map(|l| (l.item, l)).collect(),
            works: (driver.works()).map(|listed| (listed.item.number.0, listed)).collect(),
            every: EveryWork::with(driver, said.at_once(driver)),
            past,
            items: BTreeMap::new(),
        }
    }

    /// The item's work; none where the driver holds no such item, or cannot read the work's records.
    fn shown(&self, item: u64) -> Option<Shown<'a>> {
        Shown::of(self.driver, self.works.get(&item)?)
    }

    /// The item as the page works it out, worked out once; none where the driver holds no such item.
    fn item(&mut self, item: u64) -> Option<&Item> {
        if !self.items.contains_key(&item) {
            let of = self.shown(item)?;
            let worked = Item::of_listed(&of, self.driver, &self.every, self.levels, self.said.now);
            self.items.insert(item, worked);
        }
        self.items.get(&item)
    }

    /// The lines of the node and of what stands under it, at this depth.
    fn lines(&mut self, node: &Node, depth: usize, out: &mut Vec<Line>) {
        let said = self.said;
        let indent = "  ".repeat(depth);
        let named = said.item_named(self.driver, node.item);
        let text = match node.pointer {
            true => {
                let main = (self.listed.get(&node.item)).and_then(|listed| {
                    let main = self.listed.get(&listed.main_dependent?)?;
                    (main.project == listed.project).then_some(main.item)
                });
                let at = match main {
                    Some(main) => said.item_named(self.driver, main),
                    None => said.text("tree_top", &[]),
                };
                said.text(
                    "tree_pointer",
                    &[("indent", &indent), ("named", &named), ("where", &at)],
                )
            }
            false => self.whole(node, &indent, &named),
        };
        out.push(Line {
            depth,
            text,
            item: node.item,
            under: node.under(),
        });
        for child in &node.children {
            self.lines(child, depth + 1, out);
        }
    }

    /// The line of an item drawn whole.
    fn whole(&mut self, node: &Node, indent: &str, named: &str) -> String {
        let said = self.said;
        // default: every item the tree draws is one the driver holds, as the tree was drawn from it.
        let Some(of) = self.shown(node.item) else {
            return String::new();
        };
        let progress = self.progress(node.item);
        // default: as above, the driver holds the item, so it is worked out.
        let Some(item) = self.item(node.item) else {
            return String::new();
        };
        let state = said.doing(&of, &item.work, true);
        // default: nothing happened to a work since its item was added where nothing is said to have.
        let last = item.work.last.unwrap_or(item.added);
        let still = said.text("tree_still", &[("ago", &ago(said.now.0.saturating_sub(last)))]);
        let mut ended = match (node.merged.len(), node.cancelled.len()) {
            (0, 0) => String::new(),
            (merged, cancelled) => said.text(
                "tree_ended",
                &[("merged", &merged.to_string()), ("cancelled", &cancelled.to_string())],
            ),
        };
        if !node.completed.is_empty() {
            ended.push_str(&said.text("tree_completed", &[("count", &node.completed.len().to_string())]));
        }
        let past = match self.past.get(&of.head().number) {
            Some(count) => said.text("tree_past", &[("count", &count.to_string())]),
            None => String::new(),
        };
        said.text(
            "tree_line",
            &[
                ("indent", indent),
                ("named", named),
                ("state", &state),
                ("still", &still),
                ("ended", &ended),
                ("progress", &progress),
                ("past", &past),
            ],
        )
    }

    /// Of an item whose flow only delivers, what it delivers: of the items it depends on, how many merged, how many are
    /// open, and how many of those are stuck or broken. Of any other item, nothing.
    fn progress(&mut self, item: u64) -> String {
        let delivers = self.item(item).is_some_and(|item| item.work.delivers);
        if !delivers {
            return String::new();
        }
        let depends_on = self.works.get(&item).map(|listed| listed.item.depends_on.as_slice());
        let (mut merged, mut open, mut stuck) = (0, 0, 0);
        // default: the item was just worked out, so its work is among those listed.
        for on in depends_on.unwrap_or_default() {
            match self.listed.get(&on.0).map(|listed| listed.standing) {
                Some(Standing::Merged) => merged += 1,
                Some(Standing::Open) => {
                    open += 1;
                    let state = self.item(on.0).map(|item| item.work.state);
                    if matches!(state, Some(State::Stuck | State::Broken)) {
                        stuck += 1;
                    }
                }
                Some(Standing::Completed | Standing::Cancelled) | None => {}
            }
        }
        self.said.text(
            "tree_progress",
            &[
                ("merged", &merged.to_string()),
                ("open", &open.to_string()),
                ("stuck", &stuck.to_string()),
            ],
        )
    }
}

/// The view of the tree in at most `room` bytes: every line where they fit; else folded at the deepest level at which
/// they fit, each item whose items under it are folded saying how to ask for them; and where not even the top level
/// fits, as many lines as fit, and how many are left.
fn fitted(said: &Said<'_>, head: &str, lines: &[Line], room: usize) -> String {
    let size = |lines: &[String]| lines.iter().map(|line| line.len() + 1).sum::<usize>();
    let room = room.saturating_sub(head.len() + 1);
    // default: a tree of no lines is no deeper than its top.
    let deepest = lines.iter().map(|line| line.depth).max().unwrap_or_default();
    let mut given: Vec<String> = Vec::new();
    for depth in (0..=deepest).rev() {
        given = folded(said, lines, depth);
        if size(&given) <= room {
            return format!("{head}\n{}\n", given.join("\n"));
        }
    }
    // Not even the top level fits: as many of its lines as fit, and how many are left.
    let mut kept = Vec::new();
    for (at, line) in given.iter().enumerate() {
        let left = said.text("tree_left", &[("count", &(given.len() - at).to_string())]);
        if size(&kept) + line.len() + 1 + left.len() + 1 > room {
            kept.push(left);
            break;
        }
        kept.push(line.clone());
    }
    format!("{head}\n{}\n", kept.join("\n"))
}

/// The lines no deeper than `depth`, each item at that depth with items under it followed by the line that says they
/// are folded and how to ask for them.
fn folded(said: &Said<'_>, lines: &[Line], depth: usize) -> Vec<String> {
    let mut out = Vec::new();
    for line in lines.iter().filter(|line| line.depth <= depth) {
        out.push(line.text.clone());
        if line.depth == depth && line.under > 0 {
            let ask = json!({ "items": line.item }).to_string();
            out.push(said.text(
                "folded",
                &[
                    ("indent", &"  ".repeat(depth)),
                    ("count", &line.under.to_string()),
                    ("ask", &ask),
                ],
            ));
        }
    }
    out
}
