//! What whoever plans the work reads to plan it, each read answering one question, bounded, as the planner's commands
//! show it (principle `a-look-brings-back-little`): what changed in the plan since they last looked ([`PlanChanges`]),
//! where a text is mentioned ([`Hits`]), what an item waits for and what waits for it ([`Graph`]), the items an item depends on in their order ([`Layer`]), and the tags items
//! carry ([`Tags`]). Each is worked out of what the driver holds, and
//! decides nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use decide::{Decision, End, Writer};
use driver::{Driver, Kept, Layered};
use serde::{Deserialize, Serialize};
use store::standing::ItemStanding;

use crate::works::{EveryWork, ItemChanged, stuck_reason};

/// The most lines of changes an answer holds; the rest come again from the mark it gives.
pub const CHANGES: usize = 30;
/// The most hits of a search an answer holds, where the asker gives no other number.
pub const HITS: usize = 20;
/// The most items a walk of dependencies shows; past it, what is left is counted.
pub const NODES: usize = 60;
/// How many characters of the text around a hit an answer shows.
const AROUND: usize = 80;

/// An item, in a row: its number, title, level, tags and how its work stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub item: u64,
    pub work: u64,
    pub title: String,
    pub level: Option<String>,
    /// The project it belongs to, by the name the installation's settings give it; none for an item added before
    /// items had projects.
    pub project: Option<String>,
    pub tags: Vec<String>,
    pub standing: Standing,
}

/// How an item's work stands, for whoever plans the work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Standing {
    Completed,
    /// It merged.
    Merged,
    /// It was cancelled.
    Cancelled,
    /// Its item is on hold, by its own hold or by the holds of the items that depend on it.
    OnHold,
    /// Its item is outside the running scope.
    OutOfScope,
    /// The engine paused it, saying why: it waits for a person.
    Held,
    /// It goes on, or waits for something of its own flow.
    Going,
    /// A fault stopped the work.
    Fault,
}

impl Standing {
    pub(crate) fn of(driver: &Driver, kept: &Kept<'_>) -> Standing {
        if driver.fault_hold(kept.head.number).is_some() {
            return Standing::Fault;
        }
        match kept.decision() {
            Decision::Ended(End::Merged | End::MergedOutside) => Standing::Merged,
            Decision::Ended(End::Completed) => Standing::Completed,
            Decision::Ended(End::Cancelled) => Standing::Cancelled,
            Decision::Fault(_) => Standing::Fault,
            Decision::Stopped { value, .. } if value == driver::ON_HOLD => Standing::OnHold,
            Decision::Stopped { .. } => Standing::OutOfScope,
            // A pause of a person's, or of every work together, stops nothing since the running scope and holds took
            // their place (decision `only-the-engines-pause-holds-a-work`).
            _ => match decide::pause(&kept.work.records).filter(|pause| pause.counts()) {
                Some(_) => Standing::Held,
                None => Standing::Going,
            },
        }
    }

    /// Whether the work has ended.
    pub fn ended(self) -> bool {
        matches!(self, Standing::Merged | Standing::Cancelled | Standing::Completed)
    }
}

/// Every item the driver holds, as a row, with what each depends on and what depends on each, each worked out once.
struct Plan {
    rows: BTreeMap<u64, Row>,
    /// What each item depends on.
    on: BTreeMap<u64, Vec<u64>>,
    /// What depends on each item.
    by: BTreeMap<u64, Vec<u64>>,
    /// The item whose dependency on each item is its main one, of each item some item depends on.
    mains: BTreeMap<u64, u64>,
}

impl Plan {
    fn of(driver: &Driver) -> Plan {
        let mut plan = Plan {
            rows: BTreeMap::new(),
            on: BTreeMap::new(),
            by: BTreeMap::new(),
            mains: (driver.mains().iter()).map(|(of, main)| (of.0, main.0)).collect(),
        };
        for kept in driver.works() {
            let number = kept.item.number.0;
            let depends_on: Vec<u64> = kept.item.depends_on.iter().map(|on| on.0).collect();
            for on in &depends_on {
                plan.by.entry(*on).or_default().push(number);
            }
            let row = Row {
                item: number,
                work: kept.head.number.0,
                title: kept.item.title.clone(),
                level: kept.item.level.clone(),
                project: kept.item.project.clone(),
                tags: kept.item.tags.clone(),
                standing: Standing::of(driver, &kept),
            };
            plan.rows.insert(number, row);
            plan.on.insert(number, depends_on);
        }
        for by in plan.by.values_mut() {
            by.sort_unstable();
        }
        plan
    }

    /// The items one step from this one the given way.
    fn next(&self, from: u64, way: Way) -> &[u64] {
        let next = match way {
            Way::Up => self.on.get(&from),
            Way::Down => self.by.get(&from),
        };
        // default: an item nothing depends on, or that depends on nothing, has an empty list of neighbours.
        next.map(Vec::as_slice).unwrap_or_default()
    }

    /// Every item reached from this one the given way, by way of any items.
    fn reach(&self, from: u64, way: Way) -> BTreeSet<u64> {
        let mut found = BTreeSet::new();
        let mut left = vec![from];
        while let Some(next) = left.pop() {
            for reached in self.next(next, way) {
                if found.insert(*reached) {
                    left.push(*reached);
                }
            }
        }
        found.remove(&from);
        found
    }
}

/// What an item waits for and what waits for it, walked to a depth: `up`, the items it depends on, each with those it
/// depends on in turn; `down`, the items that depend on it, likewise.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    pub item: Row,
    pub up: Vec<Node>,
    pub down: Vec<Node>,
    /// How many items the walk reached past its depth or past [`NODES`], and does not show.
    pub left_out: usize,
}

/// An item reached in a walk, with those it reaches in turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub row: Row,
    /// The dependency between it and the item the walk reached it from is the main one of the item depended on.
    pub main: bool,
    /// Shown already higher in the walk: what it reaches is shown there.
    pub again: bool,
    pub next: Vec<Node>,
    /// How many items it reaches that are not shown under it, past the depth.
    pub beyond: usize,
}

/// Which way a walk goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// To what the item depends on: what it waits for.
    Up,
    /// To what depends on the item: what waits for it.
    Down,
}

impl Graph {
    /// The walk from this item, both ways where `ways` names none, to this depth; none where there is no such item.
    pub fn of(driver: &Driver, item: u64, ways: Option<Way>, depth: usize) -> Option<Graph> {
        let plan = Plan::of(driver);
        let row = plan.rows.get(&item)?;
        let mut walked = Walked {
            plan: &plan,
            shown: 0,
            left_out: 0,
        };
        let mut both = |way: Way| match ways.is_none_or(|ways| ways == way) {
            true => walked.from(item, way, depth, &mut BTreeSet::from([item])),
            false => Vec::new(),
        };
        let (up, down) = (both(Way::Up), both(Way::Down));
        Some(Graph {
            item: row.clone(),
            up,
            down,
            left_out: walked.left_out,
        })
    }
}

/// A walk under way: the plan it walks, how many items it has shown, and how many it reached and left out.
struct Walked<'a> {
    plan: &'a Plan,
    shown: usize,
    left_out: usize,
}

impl Walked<'_> {
    /// The items one step from this one the given way, each with those it reaches, to the depth left.
    fn from(&mut self, from: u64, way: Way, depth: usize, seen: &mut BTreeSet<u64>) -> Vec<Node> {
        let mut nodes = Vec::new();
        for &number in self.plan.next(from, way) {
            let Some(row) = self.plan.rows.get(&number) else {
                continue;
            };
            if self.shown >= NODES {
                self.left_out += 1;
                continue;
            }
            self.shown += 1;
            let again = !seen.insert(number);
            let (dependent, depended) = match way {
                Way::Up => (from, number),
                Way::Down => (number, from),
            };
            let main = self.plan.mains.get(&depended) == Some(&dependent);
            let (next, beyond) = match (again, depth > 1) {
                (true, _) => (Vec::new(), 0),
                (false, true) => (self.from(number, way, depth - 1, seen), 0),
                (false, false) => {
                    let beyond = self.plan.reach(number, way).len();
                    self.left_out += beyond;
                    (Vec::new(), beyond)
                }
            };
            nodes.push(Node {
                row: row.clone(),
                main,
                again,
                next,
                beyond,
            });
        }
        nodes
    }
}

/// The most items of a layer an answer holds; the rest come again from the place it gives.
pub const LAYERED: usize = 50;

/// The items an item depends on, in their order, a page of them ([`Driver::layer`]): those that have not ended, each
/// with its place in the order, then those that have, with none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    /// The item whose layer it is, with its title and project.
    pub item: u64,
    pub title: String,
    pub project: Option<String>,
    /// How many items the layer holds, and how many of them have not ended.
    pub total: usize,
    pub going: usize,
    /// The place in the layer's list the items given begin at, counted from 1.
    pub from: usize,
    pub items: Vec<LayerItem>,
}

/// An item of a layer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerItem {
    pub item: u64,
    pub title: String,
    /// The name of the flow its work runs on.
    pub flow: String,
    pub level: Option<String>,
    /// The project it belongs to; none for an item added before items had projects.
    pub project: Option<String>,
    /// Its place in the order, counted from 1; none for one that has ended.
    pub place: Option<usize>,
    pub standing: LayerStanding,
}

/// How an item of a layer stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum LayerStanding {
    Completed,
    Merged,
    Cancelled,
    /// It is on hold: `from` is the item whose hold it is, itself or an item that depends on it, and `reason` the
    /// hold's.
    OnHold {
        from: u64,
        reason: String,
    },
    /// It is outside the running scope.
    OutOfScope,
    /// Its work waits for the items it depends on.
    WaitsForItems,
    /// Its item runs, and its work holds a slot of its project or does not.
    Runs {
        slot: bool,
    },
    /// Its work is at fault or stalled, whatever holds its item: `reason` says why, as the work's summary does.
    Stuck {
        reason: String,
    },
}

impl Layer {
    /// The page of the layer of the item that begins at this place of its list, counted from 1, of at most
    /// [`LAYERED`] items; none where there is no such item.
    pub fn of(driver: &Driver, item: u64, from: usize) -> Option<Layer> {
        Layer::page(driver, item, from, LAYERED)
    }

    /// The page of the layer of the item that begins at this place of its list, counted from 1, of at most `most`
    /// items; none where there is no such item.
    pub fn page(driver: &Driver, item: u64, from: usize, most: usize) -> Option<Layer> {
        let number = store::ItemNumber(item);
        let layer = driver.layer(number)?;
        let parent = driver.work(driver.work_of_item(number)?)?;
        let going = layer
            .items
            .iter()
            .filter(|row| matches!(row, Layered::Going { .. }))
            .count();
        let at_once = driver.at_once();
        let every = EveryWork::with(driver, &at_once);
        let items = (layer.items.iter())
            .skip(from.saturating_sub(1))
            .take(most)
            .filter_map(|row| {
                let (work, place, standing) = match row {
                    Layered::Going { place, ordered } => {
                        // A work that cannot go on is stuck whatever holds its item: letting the item go would not let
                        // it go on.
                        let stuck = (driver.work(ordered.work)).and_then(|kept| stuck_reason(driver, &every, kept));
                        let standing = match (stuck, &ordered.standing) {
                            (Some(reason), _) => LayerStanding::Stuck { reason },
                            (None, ItemStanding::OnHold(hold)) => LayerStanding::OnHold {
                                from: hold.from.0,
                                reason: hold.reason.clone(),
                            },
                            (None, ItemStanding::Out) => LayerStanding::OutOfScope,
                            (None, ItemStanding::Running) if ordered.waits => LayerStanding::WaitsForItems,
                            (None, ItemStanding::Running) => LayerStanding::Runs { slot: ordered.slot },
                        };
                        (ordered.work, Some(*place), standing)
                    }
                    Layered::Ended { work, end } => {
                        let standing = match end {
                            End::Completed => LayerStanding::Completed,
                            End::Cancelled => LayerStanding::Cancelled,
                            End::Merged | End::MergedOutside => LayerStanding::Merged,
                        };
                        (*work, None, standing)
                    }
                };
                let kept = driver.work(work)?;
                Some(LayerItem {
                    item: kept.item.number.0,
                    title: kept.item.title.clone(),
                    flow: kept.head.flow.clone(),
                    level: kept.item.level.clone(),
                    project: kept.item.project.clone(),
                    place,
                    standing,
                })
            })
            .collect();
        Some(Layer {
            item,
            title: parent.item.title.clone(),
            project: parent.item.project.clone(),
            total: layer.items.len(),
            going,
            from: from.max(1),
            items,
        })
    }
}

/// The tags items carry, each with how many items carry it, and how many of those have not ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tags {
    pub tags: Vec<TagCount>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagCount {
    pub tag: String,
    pub items: usize,
    pub open: usize,
}

impl Tags {
    pub fn of(driver: &Driver) -> Tags {
        let mut counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for row in Plan::of(driver).rows.values() {
            for tag in &row.tags {
                let count = counts.entry(tag.clone()).or_default();
                count.0 += 1;
                count.1 += usize::from(!row.standing.ended());
            }
        }
        Tags {
            tags: (counts.into_iter())
                .map(|(tag, (items, open))| TagCount { tag, items, open })
                .collect(),
        }
    }
}

/// Where a text is mentioned: the items whose title, whose blocks people wrote, as their latest versions say them, or
/// whose reasons for a change say it, ignoring case. A title comes first, then the text of a block, then a reason;
/// among each, the later added item first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hits {
    pub hits: Vec<Hit>,
    /// How many more hits there are than are listed.
    pub more: usize,
}

/// A place the text is mentioned.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub item: u64,
    pub title: String,
    /// The project the item belongs to; none for an item added before items had projects.
    pub project: Option<String>,
    pub field: Field,
    /// The text around the first mention, the mention between « and », cut to about 80 characters, `…` where cut.
    pub snippet: String,
    /// How many more times the same place mentions it.
    pub again: usize,
}

/// Where in an item a text was found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Field {
    Title,
    /// The latest version of this block, which people write.
    Block {
        block: String,
    },
    /// Why a change was made, at this time.
    Why {
        time: u64,
    },
}

impl Hits {
    /// The hits of the text, at most `limit`; none for a text of no words. Why not, where a work's records keep no time
    /// for the entry that gives a reason: it is not shown as at the start of 1970.
    pub fn of(driver: &Driver, text: &str, limit: usize) -> Result<Hits, String> {
        let needle = text.to_lowercase();
        if needle.trim().is_empty() {
            return Ok(Hits {
                hits: Vec::new(),
                more: 0,
            });
        }
        let mut found: Vec<(u8, std::cmp::Reverse<u64>, Hit)> = Vec::new();
        let mut unreadable: Vec<Hit> = Vec::new();
        for kept in driver.works() {
            let item = kept.item.number.0;
            let mut place = |rank: u8, field: Field, text: &str| {
                if let Some((snippet, again)) = snippet(text, &needle) {
                    let hit = Hit {
                        item,
                        title: kept.item.title.clone(),
                        project: kept.item.project.clone(),
                        field,
                        snippet,
                        again,
                    };
                    found.push((rank, std::cmp::Reverse(item), hit));
                }
            };
            place(0, Field::Title, &kept.item.title);
            for (block, versions) in decide::versions(&kept.work.records) {
                let people = people_write(kept, &block);
                let Some(latest) = versions.last().filter(|v| people && v.by == Writer::Person) else {
                    continue;
                };
                let field = Field::Block {
                    block: block.to_string(),
                };
                match kept.work.content(&block, latest.at) {
                    Ok(Some(content)) => place(1, field, &content),
                    Ok(None) => {}
                    // A version that cannot be read is given among the hits, saying so, as it may mention the text.
                    Err(why) => unreadable.push(Hit {
                        item,
                        title: kept.item.title.clone(),
                        project: kept.item.project.clone(),
                        field,
                        snippet: why.to_string(),
                        again: 0,
                    }),
                }
            }
            for change in kept.item.changes() {
                if let Some(why) = &change.why {
                    place(2, Field::Why { time: change.at.0 }, why);
                }
            }
            let timed = |at: decide::Seq| {
                (kept.work.time_of(at).map(|time| time.0)).ok_or_else(|| {
                    format!(
                        "the records of the work of item {item} keep no time for the entry at place {}",
                        at.0
                    )
                })
            };
            let whys = (kept.work.why_cancelled.iter()).chain(kept.work.why_reopened.iter());
            for (at, why) in whys {
                place(2, Field::Why { time: timed(*at)? }, why);
            }
            for merge in &kept.work.records.outside_merges {
                if let Some(why) = &merge.why {
                    place(2, Field::Why { time: timed(merge.at)? }, why);
                }
            }
        }
        found.extend(
            unreadable
                .into_iter()
                .map(|hit| (u8::MAX, std::cmp::Reverse(hit.item), hit)),
        );
        found.sort_by_key(|(rank, item, _)| (*rank, *item));
        let more = found.len().saturating_sub(limit);
        Ok(Hits {
            hits: found.into_iter().take(limit).map(|(_, _, hit)| hit).collect(),
            more,
        })
    }
}

/// The text around the first mention of the needle, already in small letters, and how many more mentions there are;
/// none where there is none.
fn snippet(text: &str, needle: &str) -> Option<(String, usize)> {
    mention(text, needle, AROUND.saturating_sub(needle.chars().count()) / 2)
}

/// The text around the first mention of the needle, already in small letters, `side` characters on either side of it,
/// the mention between « and », `…` where the text is cut, on one line; and how many more mentions there are. None
/// where there is none.
pub(crate) fn mention(text: &str, needle: &str, side: usize) -> Option<(String, usize)> {
    let lower = text.to_lowercase();
    let first = lower.find(needle)?;
    let again = lower[first + needle.len()..].matches(needle).count();
    let end = first + needle.len();
    // Lowering may change where a letter begins; where it did, the text is shown as it is lowered.
    let same = lower.len() == text.len() && text.is_char_boundary(first) && text.is_char_boundary(end);
    let text: &str = if same { text } else { &lower };
    let before: String = text[..first]
        .chars()
        .rev()
        .take(side)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let after: String = text[end..].chars().take(side).collect();
    // Each run of white space, a line's end among them, is one space, so that the snippet is one line.
    let flat = |s: &str| {
        let mut out = String::new();
        for c in s.chars() {
            match c.is_whitespace() {
                true if out.ends_with(' ') => {}
                true => out.push(' '),
                false => out.push(c),
            }
        }
        out
    };
    let cut_before = before.len() < first;
    let cut_after = after.len() < text.len() - end;
    let snippet = format!(
        "{}{}«{}»{}{}",
        if cut_before { "…" } else { "" },
        flat(&before),
        &text[first..end],
        flat(&after),
        if cut_after { "…" } else { "" },
    );
    Some((snippet, again))
}

/// What changed in the plan since a mark: each item added, each change of an item, each cancel and each reopen, with
/// when and why, oldest first; at most [`CHANGES`], the rest coming again from the mark given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanChanges {
    pub lines: Vec<PlanLine>,
    pub left_out: usize,
    /// The mark to give next time.
    pub mark: String,
}

/// One change of the plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanLine {
    pub item: u64,
    pub title: String,
    /// The project the item belongs to; none for an item added before items had projects.
    pub project: Option<String>,
    pub time: u64,
    pub why: Option<String>,
    /// Who made the change: the owner, a session or the architect of a project; none where it was kept before who made it
    /// was kept.
    pub by: Option<work::Actor>,
    pub what: PlanChange,
}

/// What a change of the plan did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PlanChange {
    /// The item was added so.
    Added {
        level: Option<String>,
        depends_on: Vec<u64>,
        tags: Vec<String>,
    },
    /// A change of the item itself.
    Changed {
        change: ItemChanged,
    },
    Cancelled,
    /// A person wrote a text to this block of the item, and gave a reason.
    Written {
        block: String,
    },
    /// The item was ended as merged by this pull request, outside the engine.
    MergedOutside {
        pull: u64,
    },
    Reopened,
}

/// A place in the plan: the highest item read from its adding on, and for each item, how many of its changes, how many
/// of its cancels and reopens and how many of the texts written to it were read. An item up to the highest that is not
/// named had none read; one after it that is named was read from its adding, and one after it that is not is unread
/// whole. Written as the highest, then each item named with its counts, such as `12,3.2.0,14.0.1.2`; the third count
/// is left out where it is none, so that a mark written before the texts were counted is read as one that read none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanMark {
    highest: u64,
    read: BTreeMap<u64, (usize, usize, usize)>,
}

/// Why a text is no mark of the plan, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable(pub String);

impl PlanMark {
    /// Reads a mark as [`PlanMark`]'s text writes it.
    pub fn read(text: &str) -> Result<PlanMark, Unreadable> {
        let unreadable = || {
            Unreadable(format!(
                "{text:?} is not a mark of the plan: a mark is a number, then each item with its counts, such as \
                 12,3.2.0,14.0.1.2"
            ))
        };
        let number = |part: &str| -> Result<u64, Unreadable> {
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(unreadable());
            }
            part.parse().map_err(|_| unreadable())
        };
        let mut parts = text.trim().split(',');
        // default: the first piece of a split always exists, and an empty piece is refused as unreadable.
        let highest = number(parts.next().unwrap_or_default())?;
        let mut read = BTreeMap::new();
        for part in parts {
            let mut counts = part.split('.');
            let (Some(item), Some(changes), Some(ends), written, None) = (
                counts.next(),
                counts.next(),
                counts.next(),
                counts.next(),
                counts.next(),
            ) else {
                return Err(unreadable());
            };
            let item = number(item)?;
            // default: a mark written before the texts were counted names no count of them, and read none of them.
            let written = written.map_or(Ok(0), number)? as usize;
            let counts = (number(changes)? as usize, number(ends)? as usize, written);
            if read.insert(item, counts).is_some() {
                return Err(unreadable());
            }
        }
        Ok(PlanMark { highest, read })
    }

    /// Whether the item's adding was read.
    fn known(&self, item: u64) -> bool {
        item <= self.highest || self.read.contains_key(&item)
    }
}

impl fmt::Display for PlanMark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.highest)?;
        for (item, (changes, ends, written)) in &self.read {
            // Up to the highest, an item of which nothing more was read than its adding need not be named.
            if *item > self.highest || (*changes, *ends, *written) != (0, 0, 0) {
                write!(f, ",{item}.{changes}.{ends}")?;
                if *written != 0 {
                    write!(f, ".{written}")?;
                }
            }
        }
        Ok(())
    }
}

/// What is still to be given of one item, in one of its own orders: its adding, its changes, or its cancels and
/// reopens. Each is given from its first, so that what is given of each is how many of it, whatever the times say.
struct Queue {
    item: u64,
    /// 0 for the adding, 1 for the changes, 2 for the cancels and reopens, 3 for the texts written.
    kind: u8,
    /// What is left of it, the next first: its time and its line.
    left: std::collections::VecDeque<(u64, PlanLine)>,
}

impl PlanChanges {
    /// What changed since the mark, and the mark to give next time; with none, since the plan began. Refused where the
    /// mark names an item the plan has not, or says more was read of an item than it has, as a mark of another store
    /// would. The lines given are the oldest of what is left, each item's changes and its cancels and reopens given in
    /// their own orders, each from where the mark left it: a clock that went back changes which come first, and never
    /// which were given.
    pub fn of(driver: &Driver, since: Option<&PlanMark>) -> Result<PlanChanges, Unreadable> {
        // default: no mark reads from the start of the plan.
        let since = since.cloned().unwrap_or_default();
        let held: BTreeSet<u64> = driver.works().map(|kept| kept.item.number.0).collect();
        let named = std::iter::once(since.highest).chain(since.read.keys().copied());
        if let Some(missing) = named.filter(|n| *n > 0).find(|n| !held.contains(n)) {
            return Err(Unreadable(format!(
                "the mark names {}, and the plan has no such item: it is no mark of this plan",
                store::ItemNumber(missing)
            )));
        }
        let mut queues: Vec<Queue> = Vec::new();
        for kept in driver.works() {
            let number = kept.item.number.0;
            let r = &kept.work.records;
            // default: an item the mark does not name has had nothing read of it.
            let read = since.read.get(&number).copied().unwrap_or((0, 0, 0));
            // The texts a person wrote to the item with a reason, in the order they were written.
            let written: Vec<(decide::Seq, String)> = (r.written.iter())
                .filter(|written| written.by == decide::Outsider::Person)
                .filter(|written| kept.work.acted_for(written.at).is_some_and(|acted| acted.why.is_some()))
                .map(|written| (written.at, written.block.as_str().to_string()))
                .collect();
            if read.0 > kept.item.changes().len()
                || read.1 > r.cancels.len() + r.reopens.len() + r.outside_merges.len()
                || read.2 > written.len()
            {
                return Err(Unreadable(format!(
                    "the mark says more was read of {} than it has: it is no mark of this plan",
                    store::ItemNumber(number)
                )));
            }
            let line = |time: u64, why: Option<String>, by: Option<work::Actor>, what: PlanChange| PlanLine {
                item: number,
                title: kept.item.title.clone(),
                project: kept.item.project.clone(),
                time,
                why,
                by,
                what,
            };
            let acted_by = |at: decide::Seq| kept.work.acted_for(at).map(|acted| acted.by.clone());
            let mut adding = std::collections::VecDeque::new();
            if !since.known(number) {
                let first = &kept.item.first;
                let added = PlanChange::Added {
                    level: first.level.clone(),
                    depends_on: first.depends_on.iter().map(|on| on.0).collect(),
                    tags: first.tags.clone(),
                };
                let by = crate::works::added_by(kept.work);
                adding.push_back((kept.item.added.0, line(kept.item.added.0, None, by, added)));
            }
            let changes = (kept.item.changes().iter().skip(read.0))
                .map(|change| {
                    let what = PlanChange::Changed {
                        change: ItemChanged::of(&change.what),
                    };
                    (
                        change.at.0,
                        line(change.at.0, change.why.clone(), change.by.clone(), what),
                    )
                })
                .collect();
            // Each end of the work or reopening of it: a cancel, a merge outside the engine with its pull request, or a
            // reopen, by its place.
            let mut ends: Vec<(decide::Seq, Option<u64>, bool)> = (r.cancels.iter().map(|at| (*at, None, true)))
                .chain(r.reopens.iter().map(|at| (*at, None, false)))
                .chain(r.outside_merges.iter().map(|merge| (merge.at, Some(merge.pull), true)))
                .collect();
            ends.sort();
            let ends = (ends.into_iter().skip(read.1))
                .map(|(at, pull, cancel)| {
                    let time = (kept.work.time_of(at).map(|t| t.0)).ok_or_else(|| {
                        Unreadable(format!(
                            "the records of the work of item {number} keep no time for the entry at place {}",
                            at.0
                        ))
                    })?;
                    let (why, what) = match (pull, cancel) {
                        (Some(pull), _) => (
                            (r.outside_merges.iter().find(|merge| merge.at == at)).and_then(|merge| merge.why.clone()),
                            PlanChange::MergedOutside { pull },
                        ),
                        (None, true) => (kept.work.why_cancelled.get(&at).cloned(), PlanChange::Cancelled),
                        (None, false) => (kept.work.why_reopened.get(&at).cloned(), PlanChange::Reopened),
                    };
                    Ok((time, line(time, why, acted_by(at), what)))
                })
                .collect::<Result<_, Unreadable>>()?;
            let texts = (written.into_iter().skip(read.2))
                .map(|(at, block)| {
                    let time = (kept.work.time_of(at).map(|t| t.0)).ok_or_else(|| {
                        Unreadable(format!(
                            "the records of the work of item {number} keep no time for the entry at place {}",
                            at.0
                        ))
                    })?;
                    let why = kept.work.acted_for(at).and_then(|acted| acted.why.clone());
                    Ok((time, line(time, why, acted_by(at), PlanChange::Written { block })))
                })
                .collect::<Result<_, Unreadable>>()?;
            for (kind, left) in [(0, adding), (1, changes), (2, ends), (3, texts)] {
                queues.push(Queue {
                    item: number,
                    kind,
                    left,
                });
            }
        }
        // The oldest head of every queue, an item's changes and its cancels and reopens only once its adding is given.
        let mut mark = since.clone();
        let mut given = Vec::new();
        while given.len() < CHANGES {
            let next = (queues.iter().enumerate())
                .filter(|(_, q)| q.kind == 0 || mark.known(q.item))
                .filter_map(|(at, q)| q.left.front().map(|(time, _)| (*time, q.item, q.kind, at)))
                .min();
            let Some((_, item, kind, at)) = next else {
                break;
            };
            let (_, line) = queues[at].left.pop_front().expect("the head just found");
            let counts = mark.read.entry(item).or_insert((0, 0, 0));
            match kind {
                0 => {}
                1 => counts.0 += 1,
                2 => counts.1 += 1,
                _ => counts.2 += 1,
            }
            given.push(line);
        }
        // The highest grows over every item next to it that is known, which then need not be named.
        while mark.read.contains_key(&(mark.highest + 1)) {
            mark.highest += 1;
        }
        let left_out = queues.iter().map(|q| q.left.len()).sum();
        Ok(PlanChanges {
            lines: given,
            left_out,
            mark: mark.to_string(),
        })
    }
}

/// Whether people write the block of the work, as the version the work is on says; of a work on none kept, which says
/// nothing of its blocks, what a person wrote is found by the record alone.
pub(crate) fn people_write(kept: Kept<'_>, block: &decide::BlockId) -> bool {
    match kept.on.outline() {
        Some(_) => kept.from(block) == Some(flow::OWNER),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use decide::BlockId;
    use work::Work;

    use super::*;
    use crate::works::tests::{Stored, earlier, flow};

    // People write a block of a work as the version the work is on says, and any of a work on none kept. The flow
    // installed has people write the request and not the text; the earlier version, the text and not the request, so
    // that a reading of the flow installed fails each case, and the work on none kept too. Milliseconds.
    #[test]
    fn people_write_a_block_as_the_version_its_work_is_on_says_and_any_of_a_work_on_none_kept() {
        let installed = flow();
        let mut outline = flow::Outline::of(&installed);
        outline.from.remove(&BlockId::from("request"));
        outline.from.insert(BlockId::from("text"), flow::OWNER.to_string());
        let on = earlier(outline);
        let work = Work::default();
        let stored = Stored::new(&installed.name);
        let kept = stored.kept(&installed, &on, &work);
        assert!(people_write(kept, &BlockId::from("text")));
        assert!(!people_write(kept, &BlockId::from("request")));
        let none = driver::On::NotKept { end: End::Merged };
        let kept = stored.kept(&installed, &none, &work);
        assert!(people_write(kept, &BlockId::from("text")));
    }

    #[test]
    fn a_mark_is_read_as_it_is_written_and_what_is_no_mark_is_refused() {
        for text in [
            "0",
            "12",
            "12,3.2.0,7.5.1",
            "12,3.2.0,14.0.1",
            "3,5.0.0",
            "3,2.1.0.4",
            "12,3.2.0.1,14.0.1.2",
        ] {
            assert_eq!(PlanMark::read(text).map(|m| m.to_string()), Ok(text.to_string()));
        }
        for text in [
            "",
            "x",
            "3,",
            "3,2.1",
            "3,2.1.0.4.5",
            "3,2.1.0,2.0.1",
            "3,2.a.0",
            "3,2.1.0.a",
        ] {
            assert!(PlanMark::read(text).is_err(), "{text:?} was read as a mark");
        }
        // A mark given before the texts written to an item were counted names no count of them: it reads as one that
        // read none, and is written again as it was.
        assert_eq!(PlanMark::read("12,3.2.0,14.0.1"), PlanMark::read("12,3.2.0.0,14.0.1.0"));
        // An item past the highest that is named was read from its adding; one not named, not at all.
        let mark = PlanMark::read("3,5.0.0").expect("a mark");
        assert!(mark.known(2) && mark.known(5) && !mark.known(4));
        // Up to the highest, an item read no further than its adding is not named.
        assert_eq!(PlanMark::read("3,2.0.0").expect("a mark").to_string(), "3");
    }

    #[test]
    fn a_snippet_marks_the_first_mention_cuts_the_text_around_it_and_counts_the_rest() {
        assert_eq!(
            snippet("Parse the Header and the header", "header"),
            Some(("Parse the «Header» and the header".to_string(), 1))
        );
        assert_eq!(snippet("nothing here", "header"), None);
        let long = format!("{}header{}", "a".repeat(100), "b\n\nc".repeat(40));
        let (cut, again) = snippet(&long, "header").expect("a mention");
        assert_eq!(again, 0);
        assert!(cut.starts_with('…') && cut.ends_with('…'), "{cut}");
        assert!(cut.chars().count() <= AROUND + 4, "{cut}");
        assert!(!cut.contains('\n'), "{cut}");
    }
}
