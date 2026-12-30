//! Changing items after they were added: whether changes may be made is judged from the items, how far each one's work
//! has gone and what each depends on, and nothing else (principle `decide-purely`), so that the driver, which holds
//! them, and a test give it the same answer. Changes asked together are judged in the order given, each against the
//! items as the changes before it would leave them, and are made all of them or none ([`judge`]). A change of an item
//! is kept as a record of its own after the item's others, and what the item stands as is worked out of them (crate
//! `store`, [`store::Item`]); a cancel and a reopen are the work's own records.
//!
//! Every change but a reopen and making a dependency the main one is refused once the item's work has ended: nothing of
//! the work goes on, and the item is what it ended as. Which dependency is the main one changes only where the tree
//! draws the item depended on, and an item that ended may be the one that item is to stand under. Its title, level,
//! tags and what it depends on change until then, and what it continues only until its work's branch is made; a work
//! that depends on an item that has not ended waits for it where it stands. A cancel takes away no dependency on the
//! item, and an item may come to depend on a cancelled one: a dependency on a cancelled item holds as one on a merged
//! item does. One relation between items holds whatever is changed: an item that has merged depends on no item that has
//! not ended. A work with a run open of a cell that ends it, the merge, which merges it as the run finishes, is held to
//! it as if it had merged: it is not made to depend on an item that has not ended, and an item it depends on is not
//! reopened. A work with a round of such a cell under way, whose merge is being made, is not cancelled: the merge
//! counts if it lands, and a cancel is judged again once the round has ended. Nor is one whose merge request the engine
//! sent and has no answer to: the merge may be on main, and what the engine records must be what main holds. A cancel
//! is judged again once the request is answered as not landed, which the next round of the merge does by reading the
//! pull request. A work whose merge request is known to have landed has ended as merged, and takes no change. An end as
//! merged outside the engine is refused here only while a round of a cell that ends the work is under way or the work
//! has ended; a work whose merge failed, and waits for a retry or for the owner, or whose request is in doubt, takes it.
//! That the pull request it names is merged into the project's main is not judged here, which reads no host: the handle
//! that takes the change asks the project's host before the change reaches the loop (crate `service`,
//! `Handle::change`).
//!
//! An item's dependency on another may be made that other's main one ([`ItemChange::Main`]): the store keeps which one
//! is main, and moves it as the dependencies and the cancels move it (crate `store`, [`store::Mains`]). An act is
//! refused where it leaves a main dependency that goes round, which only one the act asks for can be, as the store
//! moves any other that goes round ([`store::detours`]); it is judged by what the whole act leaves, so that a
//! dependency and the main dependency it makes right can be asked together. A cancelled item is no step of the way a
//! main dependency goes round by. So is the main dependency an act asks for: it is the one the act leaves, or the act
//! is refused ([`not_main`]). The store moves a main dependency from an item that no longer depends on it, from one
//! that goes round another, and from one that another comes before in its order: the main dependency of an item is of
//! the item's own project where an item of it depends on the item, and of one not cancelled where one of those does.
//! So one asked for that way would be reported as made and not stand.
//!
//! An item's children are the items whose main dependency is on it, which the owner's page draws under it; a child is
//! open while its work has neither merged, in the engine or outside it, nor been cancelled. An act, an item added or
//! changes asked together, is held to how many open children it leaves each item with ([`Children`], [`crowding`]):
//! past the most, it is refused; past the warning, it is done and warned of. Only an item the act leaves with more
//! open children than it had counts, so that an act that lowers a count, or leaves an item already past a limit no
//! higher, is never refused.
//!
//! An item with no parent stands at a root of the owner's tree. An act is refused where it leaves an item with no
//! parent that had one before ([`new_orphans`]): the parents of an item are the items that depend on it, and of an
//! item that has not ended only those that have not ended count, as it needs one that is still to wait for it. An item
//! that stood at a root before keeps standing, and an item on a flow whose items stand at a root (`root = true` in its
//! `flow.toml`) stands there rightly, which is the only flow an item may be added as a root on, and a project has one
//! such item (decision `a-project-has-one-root`).

use std::collections::{BTreeMap, BTreeSet};

use decide::End;
use flow::Compiled;
use store::{Continues, Item, ItemChange, ItemNumber, Mains, Place};
use work::Work;

pub use store::TAG_CHARS;

/// A change of an item, as whoever plans the work asks for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// A change of the item itself: its title, level, dependencies or tags.
    Item(ItemChange),
    /// Its work is cancelled, and ends.
    Cancel,
    /// Its work ends as merged by this pull request, which was merged outside the engine. The reason asked with it is
    /// kept with it.
    MergedOutside(u64),
    /// It is reopened: it was cancelled, and its work goes on again once it is let on.
    Reopen,
}

/// An item as changes of it are judged: the item, whether its work is merging, how it ended, and whether its end is
/// letting go of what it held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    pub item: Item,
    /// Whether its work has a run open of a cell of its flow that ends the work: neither finished nor abandoned, so
    /// that the work merges as the run finishes.
    pub merging: bool,
    pub reserved: bool,
    /// Whether a round of that run is under way: the work's merge is being made, and what it comes to is not known.
    pub merge_under_way: bool,
    /// Whether a merge request the engine sent has no answer, or the answer of one is that it landed, whether or not a
    /// run that sent it is still open: the merge may be on main ([`work::Work::merge_may_have_landed`]).
    pub merge_may_have_landed: bool,
    /// How its work ended, where it has.
    pub ended: Option<End>,
    /// Whether its work's end is letting go of what it held, which a reopen would leave half done.
    pub letting_go: bool,
    /// Whether its work has made its branch: the cell of its flow that starts a work has handed in a return.
    pub placed: bool,
    /// Whether its flow has a cell that starts a work, which is what reads what an item continues.
    pub starts: bool,
    /// The level its flow holds it to, where its flow's items stand at a root and the installation names a level for
    /// them ([`root_level`]): it is at no other.
    pub root_level: Option<String>,
    /// The item whose dependency on it is its main one, as the store keeps them, where an item depends on it.
    pub main_dependent: Option<ItemNumber>,
}

/// Why a change of an item is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unchangeable {
    /// Its work has ended so: the item is what it ended as.
    Ended(End),
    /// Its work has a run open of a cell that ends it, and merges as the run finishes: it is not to depend on an item
    /// that has not ended, which would leave a merged item depending on one.
    Merging(ItemNumber),
    /// Its work has a round under way of a cell that ends it, which merges it as it ends: a cancel is not taken while
    /// the merge may land, since a work that has merged on main is not cancelled. Once the round has ended, a cancel is
    /// judged as any.
    MergeUnderWay,
    /// The engine sent a merge request for its work's pull request and has no answer to it: the merge may be on main, so
    /// a cancel is not taken. A round of the merge, or a look of the check or of completion at a main that has moved past
    /// the commit, answers the request.
    MergeInDoubt,
    /// Its work has made its branch: what an item continues is what its branch was made from.
    Placed,
    /// It would depend on an item that depends on it already, by this way: from the item it was to depend on,
    /// through each item the one before depends on, to the item itself. An item that was to depend on itself is the
    /// way of that one item.
    Circle(Vec<ItemNumber>),
    /// It does not depend on the item it was to no longer depend on.
    NotDependent(ItemNumber),
    /// Its dependency on the item `on` was to be made that item's main one, and it does not depend on it; `reversed`
    /// where `on` depends on it, so that the two were written the wrong way round.
    MainNotDependent { on: ItemNumber, reversed: bool },
    /// It does not carry the tag it was to no longer carry.
    NotTagged(String),
    /// It is to be reopened, and these items, which have merged, depend on it: a merged item would depend on one that
    /// has not ended.
    MergedDependants(Vec<ItemNumber>),
    /// It is to be reopened, and these items, whose works have a run open of a cell that ends them, depend on it: they
    /// merge as the run finishes, and a merged item would depend on one that has not ended.
    MergingDependants(Vec<ItemNumber>),
    /// It is to be reopened, and is not cancelled.
    NotCancelled,
    /// It is to be reopened, and its cancel is still letting go of what its work held.
    LettingGo,
    /// It is to be put at a level, and it is the root of its project, which is at this level and no other.
    RootLevel(String),
    /// It is to be let go on, and it was not put on hold itself: it is on hold, if it is, only with the items that
    /// depend on it, and goes on once one of them does.
    NotHeld,
    /// It is to be put in an order among what this item depends on, and that item does not depend on it.
    NotAmong(ItemNumber),
    /// Its layer, the items it depends on that have not ended, was to be put in an order that is not of that layer: the
    /// items it depends on and the order leaves out, the items the order names that it does not depend on or that
    /// have ended, and the items the order names more than once, each in the order of their numbers.
    NotTheLayer {
        missing: Vec<ItemNumber>,
        extra: Vec<ItemNumber>,
        twice: Vec<ItemNumber>,
    },
}

/// Why a change was not made: there is no item it names, what it gives is not what an item takes, or it may not be
/// made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    NoSuchItem(ItemNumber),
    /// The title it was to be given has no words.
    BlankTitle,
    /// The tag is not one an item may carry: it is empty, longer than [`TAG_CHARS`], or holds a space or a comma.
    BadTag(String),
    /// What it was to continue is no branch name or pull request number an item may name.
    BadContinues(Continues),
    /// It was to continue something, and its flow has no cell that starts a work, which would read it.
    NoStart,
    /// The pull request it was to be merged by has no number a host gives one: 0.
    BadPull,
    /// It was to be put on hold with a reason of no words: a hold says why, for whoever lets it go on.
    BlankHold,
    Unchangeable(Unchangeable),
}

/// A change refused: the place it was given at among those asked together, the first being 0, the item it names, and
/// why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotMade {
    pub at: usize,
    pub item: ItemNumber,
    pub why: Refused,
}

/// Whether each change makes its item other than it is, in the order given, or every change that is refused: none is
/// then made. The changes are judged in turn, each against the items as the changes before it that were not refused
/// would leave them, so that every refusal is said at once. `items` gives every item as it stands. A change that leaves
/// its item as it is, a title, a level or a tag it has, or an item it depends on already, is no change, and is not
/// refused for that; a title of no words is refused, as it is when an item is added. A dependency made the main one is
/// no change where it is the main one already and no change before it can move the main one of that item: a
/// dependency on the item made, or the main one taken away, or a cancel or a reopen of the item or of an item that
/// depends on it.
pub fn judge(
    items: &BTreeMap<ItemNumber, Planned>,
    changes: &[(ItemNumber, Asked)],
) -> Result<Vec<bool>, Vec<NotMade>> {
    let mut items = items.clone();
    let mut changed = Vec::new();
    let mut refused = Vec::new();
    for (at, (item, asked)) in changes.iter().enumerate() {
        match take(&mut items, *item, asked) {
            Ok(changes) => changed.push(changes),
            Err(why) => refused.push(NotMade { at, item: *item, why }),
        }
    }
    if refused.is_empty() { Ok(changed) } else { Err(refused) }
}

/// Judges one change against the items as they stand, and makes it in them where it makes its item other than it is:
/// whether it does, or why it is refused, the items then left as they were. What [`judge`] does with each change in
/// turn, for a caller that judges changes one at a time among other acts.
pub fn take(items: &mut BTreeMap<ItemNumber, Planned>, number: ItemNumber, asked: &Asked) -> Result<bool, Refused> {
    let changes = judge_one(items, number, asked)?;
    if changes {
        made(items, number, asked)?;
    }
    Ok(changes)
}

/// The changes that put the layer of an item, the items it depends on that have not ended, in this order, each judged
/// as the change it is: none where the layer stands so already, and else the fewest moves, each of an item to just
/// before the one that follows it in the order, or last. The items that already stand in the order's order among
/// themselves, the longest run of them, are not moved, and nor is an item that has ended. Refused where the item has
/// ended, or where the order is not the layer's: it names an item more than once, one the item does not depend on or
/// one that has ended, or leaves one of the layer out.
pub fn order_layer(
    items: &BTreeMap<ItemNumber, Planned>,
    parent: ItemNumber,
    wanted: &[ItemNumber],
) -> Result<Vec<ItemChange>, Refused> {
    let Some(planned) = items.get(&parent) else {
        return Err(Refused::NoSuchItem(parent));
    };
    if let Some(end) = planned.ended {
        return Err(Refused::Unchangeable(Unchangeable::Ended(end)));
    }
    let ended = |item: ItemNumber| items.get(&item).is_some_and(|other| other.ended.is_some());
    layer_moves(&planned.item.order, ended, wanted)
}

/// The moves [`order_layer`] makes, from the order of what an item depends on, ended items among it, and which of them
/// have ended.
pub fn layer_moves(
    order: &[ItemNumber],
    ended: impl Fn(ItemNumber) -> bool,
    wanted: &[ItemNumber],
) -> Result<Vec<ItemChange>, Refused> {
    let layer: Vec<ItemNumber> = order.iter().copied().filter(|item| !ended(*item)).collect();
    let mut seen = BTreeSet::new();
    let twice: BTreeSet<ItemNumber> = wanted.iter().copied().filter(|item| !seen.insert(*item)).collect();
    let mut missing: Vec<ItemNumber> = layer.iter().copied().filter(|item| !seen.contains(item)).collect();
    missing.sort_unstable();
    let extra: Vec<ItemNumber> = seen.iter().copied().filter(|item| !layer.contains(item)).collect();
    if !(missing.is_empty() && extra.is_empty() && twice.is_empty()) {
        return Err(Refused::Unchangeable(Unchangeable::NotTheLayer {
            missing,
            extra,
            twice: twice.into_iter().collect(),
        }));
    }
    // Where each item stands now, in the order the layer is in, and so the places the wanted order asks for them in.
    let now: BTreeMap<ItemNumber, usize> = layer.iter().enumerate().map(|(at, item)| (*item, at)).collect();
    let places: Vec<usize> = wanted.iter().map(|item| now[item]).collect();
    let stays = longest_rising(&places);
    let mut moves = Vec::new();
    for at in (0..wanted.len()).rev() {
        if stays[at] {
            continue;
        }
        let to = match wanted.get(at + 1) {
            Some(next) => Place::Before(*next),
            None => Place::Last,
        };
        moves.push(ItemChange::Order { item: wanted[at], to });
    }
    Ok(moves)
}

/// Which of the places belong to a longest run of them that rises, one of them where there are several: those are the
/// items that need not move.
fn longest_rising(places: &[usize]) -> Vec<bool> {
    // The end of the best run of each length found so far, and the place before each place in the run it ends.
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; places.len()];
    for (at, place) in places.iter().enumerate() {
        let length = ends.partition_point(|end| places[*end] < *place);
        before[at] = length.checked_sub(1).map(|shorter| ends[shorter]);
        match ends.get_mut(length) {
            Some(end) => *end = at,
            None => ends.push(at),
        }
    }
    let mut stays = vec![false; places.len()];
    let mut at = ends.last().copied();
    while let Some(on) = at {
        stays[on] = true;
        at = before[on];
    }
    stays
}

/// How many open children an act may leave an item with, as the installation sets it: past `warn` the act is done and
/// warned of, past `most` it is refused, where it leaves the item with more than it had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Children {
    pub warn: usize,
    pub most: usize,
}

/// An item an act leaves with more open children than it had, and more than a limit: the item, none for the item the
/// act adds, which has no number yet; how many open children it is left with; and the limit it is past.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crowded {
    pub item: Option<ItemNumber>,
    pub children: usize,
    pub limit: usize,
}

/// How many open children each item that has any has, by the main dependencies (of each item depended on, the item
/// whose dependency on it is the main one): of the items whose main dependency is on it, those that are open.
pub fn open_children(mains: &Mains, open: impl Fn(ItemNumber) -> bool) -> BTreeMap<ItemNumber, usize> {
    let mut children = BTreeMap::new();
    for (child, parent) in mains {
        if open(*child) {
            *children.entry(*parent).or_insert(0) += 1;
        }
    }
    children
}

/// What an act does to the open children of the items, held to the limits, from how many each had before it and has
/// after it ([`open_children`]): refused, with each item it leaves past `most` with more than it had; else done, with
/// each it leaves so past `warn`, to be warned of; each in the order of their numbers. `added` is the number the act
/// gave the item it adds, which is said as none.
pub fn crowding(
    before: &BTreeMap<ItemNumber, usize>,
    after: &BTreeMap<ItemNumber, usize>,
    limits: Children,
    added: Option<ItemNumber>,
) -> Result<Vec<Crowded>, Vec<Crowded>> {
    let past = |limit: usize| -> Vec<Crowded> {
        (after.iter())
            // default: an item missing from the before counts has no open children, since open_children lists only
            // items that have any.
            .filter(|(item, children)| **children > limit && **children > before.get(*item).copied().unwrap_or(0))
            .map(|(item, children)| Crowded {
                item: (Some(*item) != added).then_some(*item),
                children: *children,
                limit,
            })
            .collect()
    };
    let refused = past(limits.most);
    if refused.is_empty() {
        Ok(past(limits.warn))
    } else {
        Err(refused)
    }
}

/// An item an act leaves with no parent, that had one before it: the item, none for the item the act adds, which has no
/// number yet; and whether it has not ended, which makes it need a parent that has not ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Orphan {
    pub item: Option<ItemNumber>,
    pub unfinished: bool,
}

/// How each item's work has ended, none for one that has not.
pub type Ends = BTreeMap<ItemNumber, Option<End>>;

/// The items cancelled for the main dependency, as the store reads them: those an act leaves ended as cancelled, and
/// those whose cancel stands while their work has not ended, `unended`, which an act leaves as they are. Whether an
/// item's cancel stands is not whether its work has ended ([`Ends`]): the store asks the first alone.
pub fn cancelled(ended: &Ends, unended: &BTreeSet<ItemNumber>) -> BTreeSet<ItemNumber> {
    (ended.iter())
        .filter(|(_, end)| **end == Some(End::Cancelled))
        .map(|(item, _)| *item)
        .chain(unended.iter().copied())
        .collect()
}

/// An item as the one definition of an item at a root reads it ([`parentless`]): its number, its project, the items it
/// depends on, whether it has ended, and whether it is on a flow whose items stand at a root (`root = true` in its
/// `flow.toml`), each of numbers and projects of any kind.
pub type Node<'a, N, P> = (N, P, &'a [N], bool, bool);

/// The items that have no parent, of items each given as its number, its project, the items it depends on, whether it
/// has ended, and whether it is on a flow whose items stand at a root (`root = true` in its `flow.toml`). The parents
/// of an item are the items of its own project that depend on it: an item that only items of other projects depend on
/// stands at a root of its own project, where the owner's page draws it. An item that has not ended has no parent while
/// none that has not ended depends on it, and one that has ended while none does. An item on a flow whose items stand
/// at a root stands there rightly, and is none of these. The one definition of an item that stands at a root with no
/// parent, which the act that leaves one ([`new_orphans`]) and the owner's `wait` share.
pub fn parentless<N: Copy + Ord, P: Copy + PartialEq>(items: &[Node<'_, N, P>]) -> BTreeSet<N> {
    let project: BTreeMap<N, P> = items.iter().map(|(number, project, ..)| (*number, *project)).collect();
    // The items some item of their project depends on, and those some item of their project that has not ended depends
    // on.
    let (mut depended_on, mut waited_for) = (BTreeSet::new(), BTreeSet::new());
    for (_, of, depends_on, over, _) in items {
        for on in depends_on.iter().filter(|on| project.get(*on) == Some(of)) {
            depended_on.insert(*on);
            if !over {
                waited_for.insert(*on);
            }
        }
    }
    (items.iter())
        .filter(|(_, _, _, _, rooted)| !rooted)
        .filter(|(number, _, _, over, _)| !if *over { &depended_on } else { &waited_for }.contains(number))
        .map(|(number, ..)| *number)
        .collect()
}

/// The items that have no parent ([`parentless`]), by how each item's work has ended, an item `ends` does not hold
/// having not ended, and by the items on a flow whose items stand at a root, `rooted`.
pub fn orphaned(items: &[Item], ends: &Ends, rooted: &BTreeSet<ItemNumber>) -> BTreeSet<ItemNumber> {
    let nodes: Vec<Node<'_, ItemNumber, Option<&str>>> = (items.iter())
        .map(|item| {
            let ended = ends.get(&item.number).is_some_and(Option::is_some);
            let at_root = rooted.contains(&item.number);
            (
                item.number,
                item.project.as_deref(),
                item.depends_on.as_slice(),
                ended,
                at_root,
            )
        })
        .collect();
    parentless(&nodes)
}

/// Each item an act leaves with no parent that had one before it (or, for the item the act adds, none before it), as
/// the items and how each has ended are before the act and as it leaves them, in the order of their numbers. `rooted`
/// are the items on a flow whose items stand at a root, the item the act adds among them where it is on such a flow,
/// which stand there rightly and are left alone; `added` is the number the act gave the item it adds, which is said as
/// none. An item that stood without a parent before still does, and is not new.
pub fn new_orphans(
    before: (&[Item], &Ends),
    after: (&[Item], &Ends),
    rooted: &BTreeSet<ItemNumber>,
    added: Option<ItemNumber>,
) -> Vec<Orphan> {
    let was = orphaned(before.0, before.1, rooted);
    (orphaned(after.0, after.1, rooted).into_iter())
        .filter(|item| !was.contains(item))
        .map(|item| Orphan {
            item: (Some(item) != added).then_some(item),
            unfinished: !after.1.get(&item).is_some_and(Option::is_some),
        })
        .collect()
}

/// A main dependency an act asks for and does not leave: the item depended on, the item whose dependency on it was to
/// be the main one, and the item whose dependency the act leaves as the main one instead, none where the act leaves no
/// item depending on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotMain {
    pub of: ItemNumber,
    pub asked: ItemNumber,
    pub instead: Option<ItemNumber>,
}

/// Each main dependency an act asks for that the main dependencies it leaves do not hold. `asked` are those it asks
/// for, each by the item it is on, in the order asked: a later one over an earlier one on the same item, which the act
/// asks to move on, and so does not miss. `mains` are the main dependencies the act leaves, as the store will keep them.
pub fn not_main(asked: &[(ItemNumber, ItemNumber)], mains: &Mains) -> Vec<NotMain> {
    let last: BTreeMap<ItemNumber, ItemNumber> = asked.iter().copied().collect();
    (last.into_iter())
        .filter(|(of, by)| mains.get(of) != Some(by))
        .map(|(of, by)| NotMain {
            of,
            asked: by,
            instead: mains.get(&of).copied(),
        })
        .collect()
}

/// Whether the tag is one an item may carry; why not, where it is not.
pub fn tag_fault(tag: &str) -> Option<Refused> {
    store::tag_is_bad(tag).then(|| Refused::BadTag(tag.to_string()))
}

/// Whether the item may continue this: a pull request of a number, or a branch of a name git takes for one
/// (`git check-ref-format`: no part between slashes begins with a dot or ends with `.lock`, and no space, control
/// character, `..`, `//`, `@{`, a backslash or any of ~ ^ : ? * [) and a command takes for no option.
pub fn continues_fault(continues: &Continues) -> Option<Refused> {
    let bad = match continues {
        Continues::Pull(number) => *number == 0,
        Continues::Branch(name) => {
            name.is_empty()
                || name.starts_with(['-', '/'])
                || name.ends_with(['/', '.'])
                || name.contains("..")
                || name.contains("//")
                || name.contains("@{")
                || name == "@"
                || name
                    .split('/')
                    .any(|part| part.starts_with('.') || part.ends_with(".lock"))
                || name
                    .chars()
                    .any(|c| c <= ' ' || c == '\u{7f}' || matches!(c, '~' | '^' | ':' | '?' | '*' | '[' | '\\'))
        }
    };
    bad.then(|| Refused::BadContinues(continues.clone()))
}

/// Whether the flow has a cell whose act starts a work: the act that reads what an item continues.
pub fn starts(flow: &Compiled) -> bool {
    flow.cells.iter().any(|cell| cell.act.as_deref() == Some("start"))
}

/// The level an item on this flow is held to: the root level the installation gives, where the flow's items stand at a
/// root (`root = true` in its `flow.toml`); none for any other flow, whose items are at any level, and none where the
/// installation gives no root level.
pub fn root_level(flow: &Compiled, installed: Option<&str>) -> Option<String> {
    installed.filter(|_| flow.root.is_some()).map(str::to_string)
}

/// The level an item is added at on this flow: the one asked for or else the default, where the flow holds its items
/// to no level; the level the flow holds them to, where none is asked or that one is. Where another is asked, the
/// level asked for and the level the flow holds its items to.
pub fn added_at(
    flow: &Compiled,
    installed: Option<&str>,
    asked: Option<String>,
    default: String,
) -> Result<String, (String, String)> {
    match (root_level(flow, installed), asked) {
        (Some(root), Some(asked)) if asked != root => Err((asked, root)),
        (Some(root), _) => Ok(root),
        // default: a flow that holds its items to no level takes the level asked for, or the installation's default.
        (None, asked) => Ok(asked.unwrap_or(default)),
    }
}

/// Whether the work merges as a run finishes: a run of a cell of its flow that ends the work is open, neither finished
/// nor abandoned. A work on a flow none of whose cells ends it never merges so.
pub fn merging(flow: &Compiled, work: &Work) -> bool {
    let records = &work.records;
    let ending = flow.flow.ending();
    records.started.iter().any(|started| {
        ending.contains(&started.cell)
            && !records.finished.iter().any(|f| f.run == started.run)
            && !records.abandoned.iter().any(|a| a.run == started.run)
    })
}

/// Whether a round of a cell of the flow that ends the work is under way: the work's merge is being made, and a cancel
/// that came now would meet it ([`Unchangeable::MergeUnderWay`]).
pub fn merge_under_way(flow: &Compiled, work: &Work) -> bool {
    work.records.ending_round(flow.flow.ending())
}

/// Whether the work has made its branch: a run of a cell whose act starts a work has handed in its return. A run that
/// failed, or was refused, has not.
pub fn placed(flow: &Compiled, work: &Work) -> bool {
    let records = &work.records;
    records.started.iter().any(|started| {
        let starts = flow
            .cells
            .iter()
            .any(|cell| cell.id == started.cell && cell.act.as_deref() == Some("start"));
        starts && records.finished.iter().any(|finished| finished.run == started.run)
    })
}

/// Whether one change makes the item other than it is, or why it is refused.
fn judge_one(items: &BTreeMap<ItemNumber, Planned>, number: ItemNumber, asked: &Asked) -> Result<bool, Refused> {
    let refused = |why| Err(Refused::Unchangeable(why));
    let Some(planned) = items.get(&number) else {
        return Err(Refused::NoSuchItem(number));
    };
    let item = &planned.item;
    if *asked == Asked::Reopen {
        if planned.ended != Some(End::Cancelled) {
            return refused(Unchangeable::NotCancelled);
        }
        if planned.letting_go {
            return refused(Unchangeable::LettingGo);
        }
        // Reopened, the item holds again those that depend on it: none that merged, or that merges as a run of a cell
        // that ends it finishes, may come to wait for it. Every other, one that has started or not, waits for it again,
        // and so does one that was cancelled, once it is reopened in its turn: its walk holds it until the item has
        // ended.
        let dependants = |what: fn(&Planned) -> bool| -> Vec<ItemNumber> {
            (items.values())
                .filter(|other| other.item.depends_on.contains(&number) && what(other))
                .map(|other| other.item.number)
                .collect()
        };
        let merged = dependants(|other| matches!(other.ended, Some(End::Merged | End::MergedOutside)));
        if !merged.is_empty() {
            return refused(Unchangeable::MergedDependants(merged));
        }
        let merging = dependants(|other| other.ended.is_none() && other.merging);
        if !merging.is_empty() {
            return refused(Unchangeable::MergingDependants(merging));
        }
        return Ok(true);
    }
    // Which dependency of an item is the main one of the item depended on changes where the tree draws that item, and
    // nothing of the item it is made of, which an item that ended may be.
    if let Some(end) = planned.ended
        && !matches!(asked, Asked::Item(ItemChange::Main(_)))
    {
        return refused(Unchangeable::Ended(end));
    }
    if planned.reserved
        && matches!(
            asked,
            Asked::Cancel
                | Asked::MergedOutside(_)
                | Asked::Item(ItemChange::Hold(_) | ItemChange::HoldsBeforeMerge(_))
        )
    {
        return refused(Unchangeable::MergeInDoubt);
    }
    match asked {
        Asked::Cancel if planned.merge_under_way => refused(Unchangeable::MergeUnderWay),
        Asked::Cancel if planned.merge_may_have_landed => refused(Unchangeable::MergeInDoubt),
        Asked::Reopen | Asked::Cancel => Ok(true),
        Asked::MergedOutside(pull) if *pull == 0 => Err(Refused::BadPull),
        Asked::MergedOutside(_) if planned.merge_under_way => refused(Unchangeable::MergeUnderWay),
        Asked::MergedOutside(_) => Ok(true),
        Asked::Item(change) => match change {
            ItemChange::Title(title) if title.trim().is_empty() => Err(Refused::BlankTitle),
            ItemChange::Title(title) => Ok(*title != item.title),
            ItemChange::Level(level) => match &planned.root_level {
                Some(root) if root != level => refused(Unchangeable::RootLevel(root.clone())),
                _ => Ok(item.level.as_deref() != Some(level.as_str())),
            },
            ItemChange::Tagged(tag) => match tag_fault(tag) {
                Some(fault) => Err(fault),
                None => Ok(!item.tags.contains(tag)),
            },
            ItemChange::Untagged(tag) if !item.tags.contains(tag) => refused(Unchangeable::NotTagged(tag.clone())),
            ItemChange::Untagged(_) => Ok(true),
            ItemChange::DependsOn(on) | ItemChange::NoLongerDependsOn(on) | ItemChange::Main(on)
                if !items.contains_key(on) =>
            {
                Err(Refused::NoSuchItem(*on))
            }
            ItemChange::DependsOn(on) if item.depends_on.contains(on) => Ok(false),
            // A work that merges as its run finishes takes on no item that has not ended: an item that has ended holds
            // nothing, as a merged one does.
            ItemChange::DependsOn(on) if planned.merging && items.get(on).is_some_and(|p| p.ended.is_none()) => {
                refused(Unchangeable::Merging(*on))
            }
            ItemChange::DependsOn(on) => {
                let depends_on = |n: ItemNumber| items.get(&n).map(|p| p.item.depends_on.clone());
                match way(*on, number, &depends_on) {
                    Some(way) => refused(Unchangeable::Circle(way)),
                    None => Ok(true),
                }
            }
            ItemChange::NoLongerDependsOn(on) if !item.depends_on.contains(on) => {
                refused(Unchangeable::NotDependent(*on))
            }
            ItemChange::NoLongerDependsOn(_) => Ok(true),
            ItemChange::Main(on) if !item.depends_on.contains(on) => refused(Unchangeable::MainNotDependent {
                on: *on,
                // default: an item that is not in the graph depends on nothing.
                reversed: items
                    .get(on)
                    .is_some_and(|other| other.item.depends_on.contains(&number)),
            }),
            ItemChange::Main(on) => Ok(items.get(on).and_then(|p| p.main_dependent) != Some(number)),
            ItemChange::Continues(continues) => {
                if let Some(fault) = continues.as_ref().and_then(continues_fault) {
                    return Err(fault);
                }
                if planned.placed {
                    return refused(Unchangeable::Placed);
                }
                if continues.is_some() && !planned.starts {
                    return Err(Refused::NoStart);
                }
                Ok(item.continues != *continues)
            }
            ItemChange::Account(account) => Ok(item.account != *account),
            // A hold set again over one the architect set is a change too: whoever sets it is then its maker, who alone
            // lets the work past it.
            ItemChange::HoldsBeforeMerge(holds) => {
                Ok(item.holds_before_merge != *holds || *holds && item.architect_holds_before_merge())
            }
            ItemChange::QueueFirst(first) => Ok(item.queue_first != *first),
            ItemChange::Hold(Some(reason)) if reason.trim().is_empty() => Err(Refused::BlankHold),
            ItemChange::Hold(Some(reason)) => Ok(item.hold.as_ref() != Some(reason)),
            ItemChange::Hold(None) if item.hold.is_none() => refused(Unchangeable::NotHeld),
            ItemChange::Hold(None) => Ok(true),
            // The order is the parent's: the item moved and the one it goes before are among what the parent depends on.
            ItemChange::Order { item: moved, to } => {
                let among = |on: &ItemNumber| item.depends_on.contains(on);
                let before = match to {
                    Place::Before(before) => Some(before),
                    Place::First | Place::Last => None,
                };
                match (before.into_iter()).chain([moved]).find(|on| !among(on)) {
                    Some(stranger) => refused(Unchangeable::NotAmong(*stranger)),
                    // The order the change leaves, as the store makes it.
                    None => {
                        let mut after = item.clone();
                        after.is(change);
                        Ok(after.order != item.order)
                    }
                }
            }
            ItemChange::RepairsMain(failure) => Ok(item.repairs_main != *failure),
        },
    }
}

/// Makes what the change does to the items as they are judged: the item changed, its work cancelled, or reopened, and
/// the main dependency it makes known or not known. An item the items do not hold is refused, and nothing is made.
fn made(items: &mut BTreeMap<ItemNumber, Planned>, number: ItemNumber, asked: &Asked) -> Result<(), Refused> {
    let Some(planned) = items.get_mut(&number) else {
        return Err(Refused::NoSuchItem(number));
    };
    // What the item depends on, which a cancel or a reopen leaves as it is.
    let depends_on = planned.item.depends_on.clone();
    match asked {
        Asked::Item(change) => planned.item.is(change),
        // Cancelled, its work lets go of what it held, now or once what it has under way has ended: a reopen asked
        // with the cancel would come while it lets go.
        Asked::Cancel => {
            planned.ended = Some(End::Cancelled);
            planned.letting_go = true;
        }
        // Ended as merged outside the engine, its work lets go of what it held in the same way, and is never reopened.
        Asked::MergedOutside(_) => {
            planned.ended = Some(End::MergedOutside);
            planned.letting_go = true;
        }
        Asked::Reopen => planned.ended = None,
    }
    // Which dependency is the main one of an item is known while no change can move it, and a dependency made the main
    // one is known to be. A dependency on the item made, the main one taken away, and a cancel or a reopen of the item
    // or of an item that depends on it can move it: it is not known then, and what the store makes of it is judged by
    // what the whole act leaves ([`not_main`]).
    for other in items.values_mut() {
        let main = other.main_dependent == Some(number);
        let of = other.item.number;
        match asked {
            Asked::Item(ItemChange::Main(on)) if *on == of => other.main_dependent = Some(number),
            Asked::Item(ItemChange::DependsOn(on)) if *on == of => other.main_dependent = None,
            Asked::Item(ItemChange::NoLongerDependsOn(on)) if main && *on == of => other.main_dependent = None,
            Asked::Cancel | Asked::Reopen if of == number || depends_on.contains(&of) => other.main_dependent = None,
            _ => {}
        }
    }
    Ok(())
}

/// A way from one item to another through what each depends on, both included, where there is one: the first found,
/// taking what each depends on in the order of their numbers.
fn way(
    from: ItemNumber,
    to: ItemNumber,
    depends_on: &impl Fn(ItemNumber) -> Option<Vec<ItemNumber>>,
) -> Option<Vec<ItemNumber>> {
    let mut seen = BTreeSet::new();
    let mut way = vec![from];
    // Each item on the way, with the items it depends on that are still to be tried.
    let mut left = vec![reversed(depends_on(from))];
    // Each time round takes an item from the list at the end, and adds a list only for an item not seen before, or
    // takes away an empty list: it ends, at the latest once every list of every item reached is empty.
    loop {
        if way.last() == Some(&to) {
            return Some(way);
        }
        let next = left.last_mut()?.pop();
        match next {
            Some(next) if seen.insert(next) => {
                left.push(reversed(depends_on(next)));
                way.push(next);
            }
            Some(_) => {}
            None => {
                left.pop();
                way.pop();
            }
        }
    }
}

/// What an item depends on, the last first, so that taking from its end takes them in the order of their numbers.
fn reversed(on: Option<Vec<ItemNumber>>) -> Vec<ItemNumber> {
    // default: an item outside the planned set has no dependencies listed, and every dependency named is checked to
    // exist by judge_one.
    let mut on = on.unwrap_or_default();
    on.reverse();
    on
}

#[cfg(test)]
mod tests;
