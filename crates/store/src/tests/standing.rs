use std::collections::BTreeSet;

use work::Time;

use super::*;
use crate::{Change, First, ItemChange, Place};

/// An item of the project `p`, depending on these as it is added, after these changes.
fn item(number: u64, depends_on: &[u64], changes: Vec<ItemChange>) -> Item {
    let first = First {
        title: format!("item {number}"),
        level: None,
        project: Some("p".into()),
        depends_on: depends_on.iter().copied().map(ItemNumber).collect(),
        tags: Vec::new(),
        continues: None,
    };
    let changes = (changes.into_iter().zip(1..))
        .map(|(what, at)| Change {
            at: Time(at),
            what,
            why: None,
            by: None,
        })
        .collect();
    Item::new(ItemNumber(number), Time(0), first, changes)
}

fn set(numbers: &[u64]) -> BTreeSet<ItemNumber> {
    numbers.iter().copied().map(ItemNumber).collect()
}

fn order(items: &Items<'_>, root: u64) -> Vec<u64> {
    let mut by_place: Vec<(usize, u64)> = (items.positions(ItemNumber(root)).into_iter())
        .map(|(n, p)| (p, n.0))
        .collect();
    by_place.sort();
    by_place.into_iter().map(|(_, n)| n).collect()
}

#[test]
fn a_projects_order_walks_from_its_root_through_each_items_order() {
    // 1 is the root; it depends on 4 and 2, in that order; 4 depends on 3; 2 depends on 3 too.
    let all = [
        item(
            1,
            &[2, 4],
            vec![ItemChange::Order {
                item: ItemNumber(4),
                to: Place::Before(ItemNumber(2)),
            }],
        ),
        item(2, &[3], Vec::new()),
        item(3, &[], Vec::new()),
        item(4, &[3], Vec::new()),
    ];
    let items = Items::new(&all, BTreeSet::new(), BTreeSet::new());
    // 3 takes the earlier of its two places: under 4, which comes first.
    assert_eq!(order(&items, 1), [1, 4, 3, 2]);
    assert_eq!(items.siblings(ItemNumber(1)), [ItemNumber(4), ItemNumber(2)]);
    // An item that has ended stands in no order and is no sibling.
    let items = Items::new(&all, set(&[4]), BTreeSet::new());
    assert_eq!(order(&items, 1), [1, 2, 3]);
    assert_eq!(items.siblings(ItemNumber(1)), [ItemNumber(2)]);
}

#[test]
fn every_item_of_a_project_has_a_place_even_one_the_walk_does_not_reach() {
    let all = [
        item(1, &[2], Vec::new()),
        item(2, &[], Vec::new()),
        item(5, &[], Vec::new()),
    ];
    let items = Items::new(&all, BTreeSet::new(), BTreeSet::new());
    assert_eq!(order(&items, 1), [1, 2, 5]);
}

#[test]
fn an_item_is_on_hold_with_its_dependents_only_when_all_are() {
    let hold = |why: &str| vec![ItemChange::Hold(Some(why.into()))];
    // 3 is depended on by 1 and 2; 1 is on hold.
    let one_held = [
        item(1, &[3], hold("later")),
        item(2, &[3], Vec::new()),
        item(3, &[], Vec::new()),
    ];
    let items = Items::new(&one_held, BTreeSet::new(), BTreeSet::new());
    assert_eq!(items.hold_of(ItemNumber(3)), None);
    assert_eq!(
        items.hold_of(ItemNumber(1)),
        Some(Hold {
            from: ItemNumber(1),
            reason: "later".into()
        })
    );
    // Both on hold: 3 is too, from the first of them by number.
    let both_held = [
        item(1, &[3], hold("later")),
        item(2, &[3], hold("after the release")),
        item(3, &[], Vec::new()),
    ];
    let items = Items::new(&both_held, BTreeSet::new(), BTreeSet::new());
    assert_eq!(
        items.hold_of(ItemNumber(3)),
        Some(Hold {
            from: ItemNumber(1),
            reason: "later".into()
        })
    );
    // A dependent that has ended does not count: with 1 ended, 3 is on hold from 2 alone.
    let items = Items::new(&both_held, set(&[1]), BTreeSet::new());
    assert_eq!(items.hold_of(ItemNumber(3)).map(|h| h.from), Some(ItemNumber(2)));
    // It reaches down: 4 under 3 under 1 and 2.
    let deeper = [
        item(1, &[3], hold("later")),
        item(2, &[3], hold("later")),
        item(3, &[4], Vec::new()),
        item(4, &[], Vec::new()),
    ];
    let items = Items::new(&deeper, BTreeSet::new(), BTreeSet::new());
    assert_eq!(items.hold_of(ItemNumber(4)).map(|h| h.from), Some(ItemNumber(1)));
    // Taken off hold, it holds nothing.
    let lifted = [
        item(
            1,
            &[2],
            vec![ItemChange::Hold(Some("later".into())), ItemChange::Hold(None)],
        ),
        item(2, &[], Vec::new()),
    ];
    let items = Items::new(&lifted, BTreeSet::new(), BTreeSet::new());
    assert_eq!(items.hold_of(ItemNumber(2)), None);
}

#[test]
fn the_running_scope_reaches_down_from_each_open_item() {
    let all = [
        item(1, &[2, 5], Vec::new()),
        item(2, &[3], Vec::new()),
        item(3, &[4], Vec::new()),
        item(4, &[], Vec::new()),
        item(5, &[], Vec::new()),
    ];
    let items = Items::new(&all, BTreeSet::new(), set(&[2]));
    assert!(items.in_scope(ItemNumber(4)));
    assert!(items.in_scope(ItemNumber(2)));
    assert!(!items.in_scope(ItemNumber(1)));
    assert!(!items.in_scope(ItemNumber(5)));
    assert_eq!(items.standing(ItemNumber(5)), ItemStanding::Out);
    assert_eq!(items.standing(ItemNumber(3)), ItemStanding::Running);
    let none = Items::new(&all, BTreeSet::new(), BTreeSet::new());
    assert_eq!(none.standing(ItemNumber(1)), ItemStanding::Out);
}

// An item is on hold where every item of its project that depends on it is, and a hold is said before the running
// scope: an item on hold outside the scope stands on hold, which names why. What items of other projects depend on
// changes nothing. Reference: the answers of #1805 (a hold goes down within a project; decided before out). Fails where
// a hold is handed to an item of another project, or where an item outside the scope stands out though it is on hold.
#[test]
fn a_hold_is_handed_down_within_a_project_and_said_before_the_running_scope() {
    let of = |project: &str, mut item: Item| {
        item.project = Some(project.into());
        item
    };
    // 1, of the project `p`, is on hold and depends on 2, of `p`, and on 3 and 5, of `q`; 4, of `q`, depends on 3.
    let all = [
        item(1, &[2, 3, 5], vec![ItemChange::Hold(Some("after the release".into()))]),
        item(2, &[], Vec::new()),
        of("q", item(3, &[], Vec::new())),
        of("q", item(4, &[3], Vec::new())),
        of("q", item(5, &[], Vec::new())),
    ];
    let items = Items::new(&all, BTreeSet::new(), set(&[4]));
    let held = Hold {
        from: ItemNumber(1),
        reason: "after the release".into(),
    };
    assert_eq!(items.standing(ItemNumber(2)), ItemStanding::OnHold(held.clone()));
    assert_eq!(items.standing(ItemNumber(1)), ItemStanding::OnHold(held));
    assert_eq!(items.standing(ItemNumber(3)), ItemStanding::Running);
    // Only an item of another project depends on 5: it is held by none, and reached by none.
    assert_eq!(items.standing(ItemNumber(5)), ItemStanding::Out);
}

// An open item brings into the scope only what it depends on in its own project: what it depends on in another runs as
// that project's own items are opened. Reference: the answers of #1805. Fails where the scope goes into another project.
#[test]
fn the_running_scope_does_not_reach_into_another_project() {
    let of = |project: &str, mut item: Item| {
        item.project = Some(project.into());
        item
    };
    // 1 and 2 are of `p`, 3 and 4 of `q`: 1 depends on 2 and on 3, which depends on 4.
    let all = [
        item(1, &[2, 3], Vec::new()),
        item(2, &[], Vec::new()),
        of("q", item(3, &[4], Vec::new())),
        of("q", item(4, &[], Vec::new())),
    ];
    let items = Items::new(&all, BTreeSet::new(), set(&[1]));
    assert_eq!(items.standing(ItemNumber(2)), ItemStanding::Running);
    assert_eq!(items.standing(ItemNumber(3)), ItemStanding::Out);
    assert_eq!(items.standing(ItemNumber(4)), ItemStanding::Out);
    // With the root of each project opened, 1 and 3, every item of both runs.
    let items = Items::new(&all, BTreeSet::new(), set(&[1, 3]));
    for number in 1..=4 {
        assert_eq!(items.standing(ItemNumber(number)), ItemStanding::Running, "{number}");
    }
}

// Only an item that goes on brings what it depends on into the scope: one on hold or ended does not, though it is open.
// Reference: the answers of #1805 (held-pull). Fails where an item runs for a dependent that does not go on while its
// other one is closed.
#[test]
fn an_item_on_hold_or_ended_brings_nothing_into_the_running_scope() {
    // 3 is depended on by 1, open, and by 2, neither open nor on hold.
    let all = |changes| {
        [
            item(1, &[3], changes),
            item(2, &[3], Vec::new()),
            item(3, &[], Vec::new()),
        ]
    };
    let held = all(vec![ItemChange::Hold(Some("later".into()))]);
    let items = Items::new(&held, BTreeSet::new(), set(&[1]));
    assert_eq!(items.standing(ItemNumber(3)), ItemStanding::Out);
    let ended = all(Vec::new());
    let items = Items::new(&ended, set(&[1]), set(&[1]));
    assert_eq!(items.standing(ItemNumber(3)), ItemStanding::Out);
    // Open and going on, 1 brings it.
    let items = Items::new(&ended, BTreeSet::new(), set(&[1]));
    assert_eq!(items.standing(ItemNumber(3)), ItemStanding::Running);
}

// An item that has ended is on hold only where it was put on hold itself: what depends on it being on hold hands it
// no hold, as the owner's page reads the hold of every item, those ended too. Reference: the doc of `Items::hold_of`.
// Fails where an ended item takes the hold of the items that depend on it, which the page shows as a hold the item
// does not have.
#[test]
fn an_item_that_has_ended_is_on_hold_only_where_it_was_put_on_hold_itself() {
    let hold = |why: &str| vec![ItemChange::Hold(Some(why.into()))];
    // 1 and 2 are on hold and depend on 3, which has ended; 4, ended, was put on hold itself.
    let all = [
        item(1, &[3, 4], hold("later")),
        item(2, &[3], hold("later")),
        item(3, &[], Vec::new()),
        item(4, &[], hold("not now")),
    ];
    let items = Items::new(&all, set(&[3, 4]), BTreeSet::new());
    assert_eq!(items.hold_of(ItemNumber(3)), None);
    assert_eq!(items.hold_of(ItemNumber(4)).map(|h| h.from), Some(ItemNumber(4)));
    // Not ended, 3 is on hold with 1 and 2.
    let items = Items::new(&all, set(&[4]), BTreeSet::new());
    assert_eq!(items.hold_of(ItemNumber(3)).map(|h| h.from), Some(ItemNumber(1)));
}

// A hold on a project's root keeps every item of the project, one that an item of another project depends on too
// (#1805: under Whitefoot's held root, an item a wf-agents item depended on ran). Reference: the help of
// `wf-agents hold`: a project's root holds every item of the project.
#[test]
fn a_held_root_keeps_an_item_that_another_project_depends_on() {
    let of = |project: &str, mut item: Item| {
        item.project = Some(project.into());
        item
    };
    // 1 is the root of `p`, on hold, and depends on 2; 3 is the root of `q` and depends on 2 too.
    let all = [
        item(1, &[2], vec![ItemChange::Hold(Some("later".into()))]),
        item(2, &[], Vec::new()),
        of("q", item(3, &[2], Vec::new())),
    ];
    let items = Items::new(&all, BTreeSet::new(), set(&[1, 3]));
    assert_eq!(items.hold_of(ItemNumber(2)).map(|hold| hold.from), Some(ItemNumber(1)));
}
