//! An item left at a root of the tree: one that no item depends on, or, where it has not ended, none that has not
//! ended depends on. An act, changes asked together or an item added, is refused where it leaves one that did not stand
//! so before it, whatever flow the item is on, judged by what the whole act leaves; an item that stood at a root
//! already is left alone. The three changes the architect made on 2026-12-01 that left items at a root, each replayed
//! as it was made.

use driver::{Asked, Detour, NewItem, Orphan, Placing};
use store::ItemChange;

use super::*;

/// Why changes asked together are refused; the driver and the store are left as they were.
fn refused(h: &mut H, asked: Vec<(ItemNumber, Asked)>) -> Failed {
    h.refused(|driver, now| driver.change(now, Some("why not"), asked).map(drop))
}

/// The refusal for these items left at a root, each that has not ended or has.
fn orphaned(items: &[(ItemNumber, bool)]) -> Failed {
    Failed::Orphaned(
        (items.iter())
            .map(|(item, unfinished)| Orphan {
                item: Some(*item),
                unfinished: *unfinished,
            })
            .collect(),
    )
}

/// An item that stands at a root, which the items to depend on it come to stand under.
fn leaf(h: &mut H, title: &str) -> ItemNumber {
    h.add(NewItem {
        root: true,
        ..new_item(title, &[], "deliver")
    })
    .0
}

/// What the item depends on, as the driver holds it.
fn depends_on(h: &H, item: ItemNumber) -> Vec<ItemNumber> {
    (h.d().works())
        .find(|kept| kept.head.item == item)
        .expect("the item is there")
        .item
        .depends_on
        .clone()
}

/// The home the item was added under lets go of it: the items that depend on it are the parents it has left.
fn lose_home(h: &mut H, item: ItemNumber) {
    let home = h.homes[&item];
    h.changes(vec![(home, Asked::Item(ItemChange::NoLongerDependsOn(item)))])
        .expect("the home lets go of an item another item depends on");
}

/// Changes asked together, which the driver takes, and the works they end let go.
fn taken(h: &mut H, asked: Vec<(ItemNumber, Asked)>) {
    let (_, todos) = h.changes(asked).expect("the changes are taken");
    h.released(todos);
}

// 2026-12-01, the first: the dependency of #621 on #623, taken away, left #623 at a root.
#[test]
fn a_dependency_taken_away_that_was_the_last_parent_of_an_item_is_refused_and_moved_to_another_it_is_not() {
    let mut h = H::new();
    let (stable, _) = h.add(new_item("stable", &[], "short"));
    let (total, _) = h.add(new_item("total", &[stable], "short"));
    let (other, _) = h.add(new_item("other", &[], "short"));
    lose_home(&mut h, stable);
    let takes = (total, Asked::Item(ItemChange::NoLongerDependsOn(stable)));
    assert_eq!(refused(&mut h, vec![takes.clone()]), orphaned(&[(stable, true)]));
    // Moved to another parent in the same act, it is left with one, and the act is taken.
    let moves = (other, Asked::Item(ItemChange::DependsOn(stable)));
    taken(&mut h, vec![takes, moves]);
    assert_eq!(depends_on(&h, other), [stable]);
}

// 2026-12-01, the second: #620 was cancelled, which it may be, and then the dependency of #627 on it, taken away, left it
// at a root, which an item that has ended may not stand at either.
#[test]
fn an_item_that_ended_is_left_a_parent_as_one_that_has_not_ended_is() {
    let mut h = H::new();
    let (old, _) = h.add(new_item("old", &[], "short"));
    let (keeps, _) = h.add(new_item("keeps", &[old], "short"));
    let (other, _) = h.add(new_item("other", &[], "short"));
    lose_home(&mut h, old);
    taken(&mut h, vec![(old, Asked::Cancel)]);
    let takes = (keeps, Asked::Item(ItemChange::NoLongerDependsOn(old)));
    assert_eq!(refused(&mut h, vec![takes.clone()]), orphaned(&[(old, false)]));
    let moves = (other, Asked::Item(ItemChange::DependsOn(old)));
    taken(&mut h, vec![takes, moves]);
}

// 2026-12-01, the third: #629 was cancelled with #628, which only it depended on, under it, and then the dependency of
// #621 on #629, taken away, left #629 at a root with #628 under it. The cancel itself is refused now, for what it leaves
// at a root: the item that has not ended, which waits for no parent that has not ended.
#[test]
fn a_cancel_that_leaves_an_item_with_no_parent_that_has_not_ended_is_refused_naming_it_and_the_cancelled_one_keeps_a_parent()
 {
    let mut h = H::new();
    let (recorded, _) = h.add(new_item("recorded", &[], "short"));
    let (backwards, _) = h.add(new_item("backwards", &[recorded], "short"));
    let (total, _) = h.add(new_item("total", &[backwards], "short"));
    let (other, _) = h.add(new_item("other", &[], "short"));
    lose_home(&mut h, recorded);
    lose_home(&mut h, backwards);
    // The cancel leaves #628 with a parent that has ended alone.
    assert_eq!(
        refused(&mut h, vec![(backwards, Asked::Cancel)]),
        orphaned(&[(recorded, true)])
    );
    // Another item depends on it in the same act: it is taken.
    taken(
        &mut h,
        vec![
            (other, Asked::Item(ItemChange::DependsOn(recorded))),
            (backwards, Asked::Cancel),
        ],
    );
    // And now the dependency of #621 on #629 would leave #629 at a root.
    let takes = (total, Asked::Item(ItemChange::NoLongerDependsOn(backwards)));
    assert_eq!(refused(&mut h, vec![takes.clone()]), orphaned(&[(backwards, false)]));
    // The main dependency of #628 is not the cancelled item any more, and the act that moves #629 is judged alone.
    assert_ne!(h.d().main_dependent(recorded), Some(backwards));
}

// A reopen makes an item that has ended one that has not, which needs a parent that has not ended.
#[test]
fn a_reopen_is_refused_where_the_item_has_no_parent_that_has_not_ended() {
    let mut h = H::new();
    let (below, _) = h.add(new_item("below", &[], "short"));
    let (above, _) = h.add(new_item("above", &[below], "short"));
    lose_home(&mut h, below);
    // Both ended in the act: each has a parent, which an item that has ended is held to alone.
    taken(&mut h, vec![(below, Asked::Cancel), (above, Asked::Cancel)]);
    assert_eq!(
        refused(&mut h, vec![(below, Asked::Reopen)]),
        orphaned(&[(below, true)])
    );
    taken(&mut h, vec![(below, Asked::Reopen), (above, Asked::Reopen)]);
}

// An item on the flow that only delivers is held to it like any other: the roots of the tree are the few the owner
// names, and a nested one is not one of them. One that stood at a root already is left alone by an act of another item.
#[test]
fn an_item_that_delivers_is_left_a_parent_like_any_and_one_at_a_root_already_is_left_alone() {
    let mut h = H::new();
    let (nested, _) = h.add(new_item("nested", &[], "deliver"));
    let (top, _) = h.add(new_item("top", &[nested], "short"));
    lose_home(&mut h, nested);
    assert_eq!(
        refused(&mut h, vec![(top, Asked::Item(ItemChange::NoLongerDependsOn(nested)))]),
        orphaned(&[(nested, true)])
    );
    // The home it was added under stands at a root, as it did, and is changed as any item is.
    let home = h.homes[&nested];
    taken(&mut h, vec![(home, Asked::Item(ItemChange::Title("kept".into())))]);
    let root = leaf(&mut h, "root");
    taken(&mut h, vec![(root, Asked::Item(ItemChange::Title("kept".into())))]);
}

// What is wrong with an act is said at once: a main dependency that goes round and an item left at a root are both named.
#[test]
fn an_act_that_makes_a_main_dependency_go_round_and_leaves_an_item_at_a_root_is_refused_for_both() {
    let mut h = H::new();
    let x = leaf(&mut h, "x");
    let (z, _) = h.add(new_item("z", &[], "short"));
    let (y, _) = h.add(new_item("y", &[x, z], "short"));
    let v = leaf(&mut h, "v");
    let (w, _) = h.add(new_item("w", &[v], "short"));
    let asked = vec![
        (z, Asked::Item(ItemChange::DependsOn(x))),
        (w, Asked::Item(ItemChange::NoLongerDependsOn(v))),
    ];
    assert_eq!(
        refused(&mut h, asked),
        Failed::Several(vec![
            Failed::Detour(vec![Detour {
                of: x,
                main: y,
                through: z
            }]),
            orphaned(&[(v, true)]),
        ])
    );
}

// An item is added where it stands: under an item, which then depends on it and says why, or as a root of the owner's
// naming.
#[test]
fn an_item_is_added_under_an_item_which_comes_to_depend_on_it_or_as_a_root_on_a_flow_that_only_delivers() {
    let mut h = H::new();
    let top = leaf(&mut h, "top");
    let (item, _) = h.add(NewItem {
        under: vec![top],
        ..new_item("under", &[], "short")
    });
    assert_eq!(depends_on(&h, top), [item]);
    assert_eq!(h.d().main_dependent(item), Some(top));
    // The dependency the add made of it is kept with a reason, as every change of an item is: it was added under it.
    let reasons: Vec<Option<String>> = (h.d().works())
        .find(|kept| kept.head.item == top)
        .expect("the item is there")
        .item
        .changes
        .iter()
        .map(|change| change.why.clone())
        .collect();
    assert_eq!(reasons, [Some(driver::ADDED_UNDER.to_string())]);
    // The root of the owner's naming, on the flow that only delivers, has no item over it.
    assert_eq!(h.d().main_dependent(top), None);
}

// An add that says no place, two, or a root of a flow that does work of its own is refused, and nothing changes.
#[test]
fn an_item_added_with_no_place_or_two_or_a_root_of_a_flow_that_does_work_is_refused() {
    let mut h = H::new();
    let top = leaf(&mut h, "top");
    let attempt = |h: &mut H, new: NewItem| h.refused(|d, now| d.add(now, new).map(drop));
    assert_eq!(
        attempt(&mut h, new_item("nowhere", &[], "short")),
        Failed::NoPlace(Placing::Nowhere)
    );
    assert_eq!(
        attempt(
            &mut h,
            NewItem {
                under: vec![top],
                root: true,
                ..new_item("both", &[], "deliver")
            }
        ),
        Failed::NoPlace(Placing::UnderAndRoot)
    );
    assert_eq!(
        attempt(
            &mut h,
            NewItem {
                root: true,
                ..new_item("works", &[], "short")
            }
        ),
        Failed::NoPlace(Placing::NotARoot("short".into()))
    );
    assert_eq!(
        attempt(
            &mut h,
            NewItem {
                under: vec![ItemNumber(99)],
                ..new_item("nothing there", &[], "short")
            }
        ),
        Failed::NoSuchItem(ItemNumber(99))
    );
}

// What an item added under another comes to be to it is judged as a change of that item to depend on it would be.
#[test]
fn an_item_added_under_an_item_is_held_to_what_that_leaves_as_a_change_of_it_is() {
    let mut h = H::new();
    // The item the new one depends on stands under its home, a main dependent that would reach it through the new item.
    let (below, _) = h.add(new_item("below", &[], "short"));
    let home = h.homes[&below];
    let adding = ItemNumber(h.d().works().count() as u64 + 1);
    let new = NewItem {
        under: vec![home],
        ..new_item("between", &[below], "short")
    };
    let failed = h.refused(|d, now| d.add(now, new).map(drop));
    assert_eq!(
        failed,
        Failed::Detour(vec![Detour {
            of: below,
            main: home,
            through: adding
        }])
    );
}
