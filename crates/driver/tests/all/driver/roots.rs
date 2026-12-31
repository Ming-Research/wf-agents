//! An item left at a root of the tree: one that no item of its own project depends on, or, where it has not ended, none
//! of its project that has not ended depends on. An act, changes asked together or an item added, is refused where it
//! leaves one that did not stand so before it, whatever flow the item is on but a flow whose items stand at a root
//! (`root = true`), judged by what the whole act leaves; an item that stood at a root already is left alone, and an
//! item of such a flow stands at one rightly. The three changes the architect made on 2026-12-01 that left items at a
//! root, and the three items added under an item of another project on 2026-12-03, each replayed as it was made.

use driver::changes::Refused;
use driver::{Asked, Detour, NewItem, NotMade, Orphan, Placing, Unchangeable};
use store::ItemChange;

use super::*;

/// Why changes asked together are refused; the driver and the store are left as they were.
fn refused(h: &mut H, asked: Vec<(ItemNumber, Asked)>) -> Failed {
    h.refused(|driver, now| {
        driver
            .change(now, Some("why not"), &work::Actor::Owner, asked)
            .map(drop)
    })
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

/// The root of the tests' project, added first, on the flow of the tests' homes, whose items stand at a root: the items
/// of the project that a test adds with no place stand under it, each under a home of its own, and a project has one.
fn the_root(h: &mut H, title: &str) -> ItemNumber {
    h.add(NewItem {
        root: true,
        ..new_item(title, &[], support::HOME)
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
    // The root of the project stands at a root as it did, and is changed as any item is.
    let root = h.d().root_of(support::PROJECT).expect("the project has its root");
    assert_ne!(root, h.homes[&nested], "the home of an item is under the root");
    taken(&mut h, vec![(root, Asked::Item(ItemChange::Title("kept".into())))]);
}

// What is wrong with an act is said at once: a main dependency it chose that goes round and an item left at a root are
// both named. The item left at a root is on a flow whose items do not stand at one: an item of such a flow stands there
// rightly.
#[test]
fn an_act_that_makes_a_main_dependency_go_round_and_leaves_an_item_at_a_root_is_refused_for_both() {
    let mut h = H::new();
    let (z, _) = h.add(new_item("z", &[], "short"));
    let (y, _) = h.add(new_item("y", &[z], "short"));
    let (x, _) = h.add(NewItem {
        under: vec![y],
        ..new_item("x", &[], "short")
    });
    let (v, _) = h.add(new_item("v", &[], "short"));
    let (w, _) = h.add(new_item("w", &[v], "short"));
    lose_home(&mut h, v);
    // y, the main dependency of x, is asked to stay as z comes to depend on x: the store would else move x under z.
    let asked = vec![
        (z, Asked::Item(ItemChange::DependsOn(x))),
        (y, Asked::Item(ItemChange::Main(x))),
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

// An item is added where it stands: under an item, which then depends on it and says why, or as a root, on a flow whose
// items stand at one.
#[test]
fn an_item_is_added_under_an_item_which_comes_to_depend_on_it_or_as_a_root_on_a_flow_whose_items_stand_at_one() {
    let mut h = H::new();
    let top = the_root(&mut h, "top");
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
        .changes()
        .iter()
        .map(|change| change.why.clone())
        .collect();
    assert_eq!(reasons, [Some(driver::ADDED_UNDER.to_string())]);
    // The root, on a flow whose items stand at one, has no item over it.
    assert_eq!(h.d().main_dependent(top), None);
}

// An add that says no place, two, or a root of a flow that does not say its items stand at one is refused, and nothing
// changes: an agent's flow and the flow of a deliverable item alike, which says no such thing. The engine reads it from
// the flow's key, and names no flow (principle engine-knows-no-cell). Fails where a flow with no agent's cell is still
// taken for one whose items stand at a root.
#[test]
fn an_item_added_with_no_place_or_two_or_a_root_of_a_flow_that_does_not_stand_at_one_is_refused() {
    let mut h = H::new();
    let top = the_root(&mut h, "top");
    let attempt = |h: &mut H, new: NewItem| h.refused(|d, now| d.add(now, new, &work::Actor::Owner).map(drop));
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
                root: true,
                ..new_item("delivers", &[], "deliver")
            }
        ),
        Failed::NoPlace(Placing::NotARoot("deliver".into()))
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

// An item on a flow whose items stand at a root stands there rightly: the root of the project, left with no item over
// it as it was added. An item of a flow that does not say so, a deliverable item among them, left so is refused. Fails
// where the parent check counts the root as an item left at a root, or stops counting an item of another flow.
#[test]
fn an_item_on_a_flow_whose_items_stand_at_a_root_is_no_orphan_there_and_one_on_another_flow_is() {
    let mut h = H::new();
    let top = the_root(&mut h, "top");
    let (nested, _) = h.add(NewItem {
        under: vec![top],
        ..new_item("nested", &[], "deliver")
    });
    // The root has no item over it, and is changed as any item is.
    assert_eq!(h.d().main_dependent(top), None);
    taken(&mut h, vec![(top, Asked::Item(ItemChange::Title("kept".into())))]);
    assert_eq!(
        refused(&mut h, vec![(top, Asked::Item(ItemChange::NoLongerDependsOn(nested)))]),
        orphaned(&[(nested, true)])
    );
}

/// The refusal of an item added to the project of the tests, whose root is `top`.
fn has_root(top: ItemNumber) -> Failed {
    Failed::NoPlace(Placing::HasRoot {
        project: support::PROJECT.to_string(),
        root: top,
    })
}

/// The driver's answer to an item added by the owner, which it refuses.
fn refused_add(h: &mut H, new: NewItem) -> Failed {
    h.refused(|d, now| d.add(now, new, &work::Actor::Owner).map(drop))
}

// A project has one root: a second item added as a root, on a flow whose items stand at a root, is refused where its
// project has its root already, and adds no work. Fails where the second is added.
#[test]
fn a_second_root_of_a_project_is_refused() {
    let mut h = H::new();
    let top = the_root(&mut h, "top");
    let before = h.d().works().count();
    let second = NewItem {
        root: true,
        ..new_item("second", &[], support::HOME)
    };
    assert_eq!(refused_add(&mut h, second), has_root(top));
    assert_eq!(h.d().works().count(), before, "the refused item has no work");
}

// An item of a flow whose items stand at a root is no more added under an item of a project that has its root: it would
// be a second architect under the first. Fails where a check on `root` alone is made.
#[test]
fn a_root_flow_item_added_under_an_item_of_a_project_with_a_root_is_refused() {
    let mut h = H::new();
    let top = the_root(&mut h, "top");
    let before = h.d().works().count();
    let nested = NewItem {
        under: vec![top],
        ..new_item("nested", &[], support::HOME)
    };
    assert_eq!(refused_add(&mut h, nested), has_root(top));
    assert_eq!(h.d().works().count(), before, "the refused item has no work");
}

// The root whose work was cancelled is the project's root still: a second is refused, and the way back is a reopen.
// Fails where only the works that go on are looked at.
#[test]
fn a_cancelled_root_still_makes_a_second_root_refused() {
    let mut h = H::new();
    let top = the_root(&mut h, "top");
    taken(&mut h, vec![(top, Asked::Cancel)]);
    let second = NewItem {
        root: true,
        ..new_item("second", &[], support::HOME)
    };
    assert_eq!(refused_add(&mut h, second), has_root(top));
}

// What the rule leaves alone: the root of another project is added, and an item of a flow whose items do not stand at a
// root is added under the root of a project that has one.
#[test]
fn a_root_of_another_project_and_an_item_under_the_root_are_added() {
    let mut h = H::new();
    let top = the_root(&mut h, "top");
    let other = NewItem {
        root: true,
        project: "other".to_string(),
        ..new_item("other", &[], support::HOME)
    };
    let (other, _) = h.add(other);
    assert_eq!(h.d().root_of("other"), Some(other));
    assert_eq!(h.d().root_of(support::PROJECT), Some(top));
    let (under, _) = h.add(NewItem {
        under: vec![top],
        ..new_item("under", &[], "deliver")
    });
    assert!(
        depends_on(&h, top).contains(&under),
        "the root waits for the item under it"
    );
    assert_eq!(h.d().root_of(support::PROJECT), Some(top));
}

// What an item added under another comes to be to it is judged as a change of that item to depend on it would be: the
// item the new one depends on stands under its home, which reaches it through the new item, so it goes under the new
// item, as it does where home comes to depend on the new item by a change.
#[test]
fn an_item_added_under_an_item_is_held_to_what_that_leaves_as_a_change_of_it_is() {
    let mut h = H::new();
    let (below, _) = h.add(new_item("below", &[], "short"));
    let home = h.homes[&below];
    assert_eq!(h.d().main_dependent(below), Some(home));
    let (between, _) = h.add(NewItem {
        under: vec![home],
        ..new_item("between", &[below], "short")
    });
    assert!(
        depends_on(&h, home).contains(&between),
        "home waits for the item under it"
    );
    assert_eq!(h.d().main_dependent(below), Some(between));
    assert_eq!(h.d().main_dependent(between), Some(home));
}

// An item is not added under an item whose work has ended: that item would come to depend on it, which an item that has
// ended takes no more, whatever it would leave at a root.
#[test]
fn an_item_is_not_added_under_an_item_that_has_ended() {
    let mut h = H::new();
    let (top, _) = h.add(new_item("top", &[], "short"));
    taken(&mut h, vec![(top, Asked::Cancel)]);
    let new = NewItem {
        under: vec![top],
        ..new_item("late", &[], "short")
    };
    assert_eq!(
        h.refused(|d, now| d.add(now, new, &work::Actor::Owner).map(drop)),
        Failed::NotChanged {
            asked: 1,
            refused: vec![NotMade {
                at: 0,
                item: top,
                why: Refused::Unchangeable(Unchangeable::Ended(End::Cancelled)),
            }],
        }
    );
}

/// An item of this project, which has its home as every item has.
fn in_project(h: &mut H, project: &str, title: &str, depends_on: &[ItemNumber]) -> ItemNumber {
    let new = NewItem {
        project: project.to_string(),
        ..new_item(title, depends_on, "short")
    };
    h.add(new).0
}

// 2026-12-03: three items of two projects were added under one item of a third, which the engine took for their parent,
// and each stood at a root of the page of its own project. An item is added under items of its own project: where the
// only item it stands under is of another, it has no parent, and the add is refused and leaves nothing.
#[test]
fn an_item_added_under_an_item_of_another_project_is_refused_as_it_would_stand_at_a_root_of_its_own() {
    let mut h = H::new();
    let over = in_project(&mut h, "w", "over", &[]);
    let before = h.d().works().count();
    for (title, project) in [("first", "f"), ("second", "f"), ("third", "h")] {
        let new = NewItem {
            under: vec![over],
            project: project.to_string(),
            ..new_item(title, &[], "short")
        };
        let failed = h.refused(|d, now| d.add(now, new, &work::Actor::Owner).map(drop));
        assert_eq!(
            failed,
            Failed::Orphaned(vec![Orphan {
                item: None,
                unfinished: true
            }]),
            "{title} of {project}"
        );
    }
    assert_eq!(h.d().works().count(), before, "an item was added");
    // Under an item of its own project it is added, and the item of the other project may depend on it as well.
    let (home, _) = h.add(NewItem {
        project: "f".to_string(),
        root: true,
        ..new_item("home of f", &[], support::HOME)
    });
    let (item, _) = h.add(NewItem {
        under: vec![home],
        project: "f".to_string(),
        ..new_item("first", &[], "short")
    });
    taken(&mut h, vec![(over, Asked::Item(ItemChange::DependsOn(item)))]);
    assert_eq!(depends_on(&h, over), [item]);
}

// What the items of another project depend on is no parent in its own: an item whose only parent in its project is
// taken away stands at a root of it, whatever else depends on it, and is moved to a parent of its project in the same
// act, or the act is refused naming it.
#[test]
fn a_dependency_taken_away_that_was_the_last_parent_in_its_project_is_refused_whoever_else_depends_on_the_item() {
    let mut h = H::new();
    let x = in_project(&mut h, "f", "x", &[]);
    let _of_another_project = in_project(&mut h, "w", "of another project", &[x]);
    let p = in_project(&mut h, "f", "p", &[]);
    let home = h.homes[&x];
    let leaves = (home, Asked::Item(ItemChange::NoLongerDependsOn(x)));
    // The home was its parent in its project, and the item of project w, which depends on it, is none.
    assert_eq!(refused(&mut h, vec![leaves.clone()]), orphaned(&[(x, true)]));
    // Given a parent of its project in the same act, the home lets go of it.
    taken(&mut h, vec![leaves, (p, Asked::Item(ItemChange::DependsOn(x)))]);
    assert_eq!(h.d().main_dependent(x), Some(p));
}

/// Adds items x, p and q of project f, p and q each depending on x, with the harness's checks turned off and left off:
/// a check after each call took about 20 ms on CI, and what the tests below hold is what the changes made after these
/// adds keep. Gives x, p, and the home of f, which x stands under.
fn x_under_p_and_q(h: &mut H) -> (ItemNumber, ItemNumber, ItemNumber) {
    h.checking = false;
    let x = in_project(h, "f", "x", &[]);
    let p = in_project(h, "f", "p", &[x]);
    in_project(h, "f", "q", &[x]);
    (x, p, h.homes[&x])
}

// What the driver keeps of when an item was last stopped being depended on, which says since when an item stands at a
// root on the owner's page, is the latest such change of each project: a change made at a time before one kept, as a
// clock set back makes it, leaves the later time. The harness holds it, after each act, to a pass over every change of
// every item. Fails where the latest is taken as the last made.
#[test]
fn the_latest_time_a_project_stopped_depending_on_an_item_is_kept_where_a_later_change_has_an_earlier_time() {
    let mut h = H::new();
    let (x, p, home) = x_under_p_and_q(&mut h);
    h.checking = true;
    taken(&mut h, vec![(home, Asked::Item(ItemChange::NoLongerDependsOn(x)))]);
    let first = (h.d().released_since(x, Some("f"))).expect("the home let go of x");
    // p lets go of x at a time before the home did, as a clock set back gives it.
    h.clock = first.0 - 10_000;
    taken(&mut h, vec![(p, Asked::Item(ItemChange::NoLongerDependsOn(x)))]);
    assert_eq!(
        h.d().released_since(x, Some("f")),
        Some(first),
        "the later time is kept"
    );
    assert_eq!(
        h.d().released_since(x, Some("w")),
        None,
        "no item of w stopped depending on x"
    );
}

// The driver opened again reads from the items' changes the latest time each project stopped depending on an item, as
// it kept it, where a later change has an earlier time. The harness's checks stay off: the test above holds the acts
// to them, and this one holds the opening alone. Fails where the opening misses a change or takes the last made.
#[test]
fn the_latest_time_a_project_stopped_depending_on_an_item_is_read_again_from_the_changes_as_the_driver_opens() {
    let mut h = H::new();
    let (x, p, home) = x_under_p_and_q(&mut h);
    taken(&mut h, vec![(home, Asked::Item(ItemChange::NoLongerDependsOn(x)))]);
    let first = (h.d().released_since(x, Some("f"))).expect("the home let go of x");
    h.clock = first.0 - 10_000;
    taken(&mut h, vec![(p, Asked::Item(ItemChange::NoLongerDependsOn(x)))]);
    h.reopen();
    assert_eq!(
        h.d().released_since(x, Some("f")),
        Some(first),
        "read again from the changes as the driver opens"
    );
    assert_eq!(
        h.d().released_since(x, Some("w")),
        None,
        "no item of w stopped depending on x"
    );
    assert_eq!(
        h.d().released_since(p, Some("f")),
        None,
        "no item stopped depending on p"
    );
}

// A root of a project the owner named stays one that an item of another project depends on, and is left alone by an act
// that leaves it as it stood, as every item at a root is.
#[test]
fn a_root_of_a_project_is_depended_on_by_an_item_of_another_and_left_alone() {
    let mut h = H::new();
    let root = h
        .add(NewItem {
            project: "f".to_string(),
            root: true,
            ..new_item("root of f", &[], support::HOME)
        })
        .0;
    let (other, _) = h.add(NewItem {
        project: "w".to_string(),
        ..new_item("of w", &[root], "short")
    });
    taken(&mut h, vec![(other, Asked::Item(ItemChange::Title("kept".into())))]);
    taken(&mut h, vec![(root, Asked::Item(ItemChange::Title("kept".into())))]);
    // Another item of project w comes to depend on it, which leaves it where it stood.
    let later = in_project(&mut h, "w", "later", &[]);
    taken(&mut h, vec![(later, Asked::Item(ItemChange::DependsOn(root)))]);
    assert_eq!(depends_on(&h, later), [root]);
}

// Corner cases of the rule, each judged by the same reference as the rest of this file: the owner's page draws an item
// at a root where no item of its own project depends on it, or, for one that has not ended, none of its project that
// has not ended does (decision `an-item-needs-a-parent`).

// An item added under items of two projects has a parent of its own project in one of them, which is enough: the rule
// asks for one parent of its own project, not that every item it stands under is of it.
#[test]
fn an_item_added_under_items_of_two_projects_has_a_parent_where_one_is_of_its_own() {
    let mut h = H::new();
    let over = in_project(&mut h, "w", "over", &[]);
    let (home, _) = h.add(NewItem {
        project: "f".to_string(),
        root: true,
        ..new_item("home of f", &[], support::HOME)
    });
    let (item, _) = h.add(NewItem {
        under: vec![over, home],
        project: "f".to_string(),
        ..new_item("of f", &[], "short")
    });
    assert_eq!(depends_on(&h, over), [item]);
    assert_eq!(depends_on(&h, home), [item]);
}

// A parent that has ended is no parent of an item that has not: the item below two parents stands at a root once both
// have ended, though one of them ended in an earlier act and the other ends in this.
#[test]
fn an_item_that_has_not_ended_is_left_at_a_root_where_its_last_parent_ends_after_another_ended_before() {
    let mut h = H::new();
    let (below, _) = h.add(new_item("below", &[], "short"));
    let (above, _) = h.add(new_item("above", &[below], "short"));
    // The home is one of its two parents and ends first, which is allowed as the other stays.
    let home = h.homes[&below];
    taken(&mut h, vec![(home, Asked::Cancel)]);
    assert_eq!(
        refused(&mut h, vec![(above, Asked::Cancel)]),
        orphaned(&[(below, true)])
    );
    // Both ended in one act, below with them, each left a parent that has ended, which is all one that has ended needs.
    taken(&mut h, vec![(above, Asked::Cancel), (below, Asked::Cancel)]);
}

// An end as merged outside the engine ends the item as a cancel does, and leaves its children as it does.
#[test]
fn an_end_as_merged_outside_the_engine_that_leaves_an_item_at_a_root_is_refused() {
    let mut h = H::new();
    let (below, _) = h.add(new_item("below", &[], "short"));
    let (above, _) = h.add(new_item("above", &[below], "short"));
    lose_home(&mut h, below);
    assert_eq!(
        refused(&mut h, vec![(above, Asked::MergedOutside(7))]),
        orphaned(&[(below, true)])
    );
}

// Each item an act leaves at a root is named, in the order of the numbers, whatever order the act asked in.
#[test]
fn every_item_an_act_leaves_at_a_root_is_named_in_the_order_of_their_numbers() {
    let mut h = H::new();
    let top = the_root(&mut h, "top");
    let mut under = Vec::new();
    for title in ["a", "b", "c"] {
        let new = NewItem {
            under: vec![top],
            ..new_item(title, &[], "short")
        };
        under.push(h.add(new).0);
    }
    let mut asked = Vec::new();
    let mut left = Vec::new();
    for item in under.iter().rev() {
        asked.push((top, Asked::Item(ItemChange::NoLongerDependsOn(*item))));
    }
    for item in &under {
        left.push((*item, true));
    }
    assert_eq!(refused(&mut h, asked), orphaned(&left));
}

// An item moved in one act from a parent of its project to one of another project has no parent in its own.
#[test]
fn an_item_moved_to_a_parent_of_another_project_is_left_at_a_root_of_its_own() {
    let mut h = H::new();
    let x = in_project(&mut h, "f", "x", &[]);
    let other = in_project(&mut h, "w", "of w", &[]);
    let home = h.homes[&x];
    let moves = vec![
        (home, Asked::Item(ItemChange::NoLongerDependsOn(x))),
        (other, Asked::Item(ItemChange::DependsOn(x))),
    ];
    assert_eq!(refused(&mut h, moves), orphaned(&[(x, true)]));
}

// An item added under an item it depends on would be a circle, which is refused as a change of the item would be, and
// the add leaves nothing.
#[test]
fn an_item_added_under_an_item_it_depends_on_is_refused_as_a_circle() {
    let mut h = H::new();
    let (below, _) = h.add(new_item("below", &[], "short"));
    let new = NewItem {
        under: vec![below],
        ..new_item("round", &[below], "short")
    };
    let failed = h.refused(|d, now| d.add(now, new, &work::Actor::Owner).map(drop));
    let Failed::NotChanged { refused, .. } = &failed else {
        panic!("{failed:?}")
    };
    assert!(matches!(
        refused[..],
        [NotMade {
            why: Refused::Unchangeable(Unchangeable::Circle(_)),
            ..
        }]
    ));
}

/// The level of the item of this work, as the driver holds it.
fn level_of(h: &H, work: WorkNumber) -> Option<String> {
    h.d().work(work).expect("the work is there").item.level.clone()
}

// The level of a project's root: an item added on a flow whose items stand at a root is at the level the installation
// holds them to where it asks for none, is refused at another, and is taken at that one; an item on any other flow is at
// the level it asks for. Fails where an item asked for no level is given the default, or where another level is taken.
#[test]
fn an_item_on_a_flow_whose_items_stand_at_a_root_is_added_at_the_root_level_and_at_no_other() {
    let mut h = H::new();
    h.hold_root_level("2");
    let wrong = NewItem {
        root: true,
        level: Some("1".to_string()),
        ..new_item("home", &[], support::HOME)
    };
    let failed = h.refused(|driver, now| driver.add(now, wrong, &work::Actor::Owner).map(drop));
    assert_eq!(
        failed,
        Failed::WrongLevel {
            flow: support::HOME.to_string(),
            asked: "1".to_string(),
            root_level: "2".to_string()
        }
    );
    // Asked for none, it is given the root level, not the default "1".
    let (_, unasked) = h.add(NewItem {
        root: true,
        level: None,
        ..new_item("home", &[], support::HOME)
    });
    assert_eq!(level_of(&h, unasked).as_deref(), Some("2"));
    // Another flow's items are at the level they ask for, the root level held or not.
    let (_, other) = h.add(new_item("other", &[], "short"));
    assert_eq!(level_of(&h, other).as_deref(), Some("1"));
}

#[test]
fn an_item_on_a_flow_whose_items_stand_at_a_root_is_taken_at_the_root_level_asked_for() {
    let mut h = H::new();
    h.hold_root_level("2");
    let (_, asked) = h.add(NewItem {
        root: true,
        level: Some("2".to_string()),
        ..new_item("home", &[], support::HOME)
    });
    assert_eq!(level_of(&h, asked).as_deref(), Some("2"));
}

#[test]
fn where_no_root_level_is_held_the_level_asked_for_or_the_default_is_taken_as_before() {
    let mut h = H::new();
    let (_, asked) = h.add(NewItem {
        root: true,
        level: Some("1".to_string()),
        default_level: "2".to_string(),
        ..new_item("home", &[], support::HOME)
    });
    assert_eq!(level_of(&h, asked).as_deref(), Some("1"));
}

#[test]
fn the_root_of_a_project_is_put_at_no_other_level_than_the_root_level_alone_or_among_changes() {
    let mut h = H::new();
    h.hold_root_level("2");
    let root = h
        .add(NewItem {
            root: true,
            level: None,
            ..new_item("home", &[], support::HOME)
        })
        .0;
    let (other, _) = h.add(new_item("other", &[], "short"));
    let refusal = |why: Unchangeable| Failed::NotChanged {
        asked: 1,
        refused: vec![NotMade {
            at: 0,
            item: root,
            why: Refused::Unchangeable(why),
        }],
    };
    let down = (root, Asked::Item(ItemChange::Level("1".to_string())));
    assert_eq!(
        refused(&mut h, vec![down.clone()]),
        refusal(Unchangeable::RootLevel("2".to_string()))
    );
    // Among changes of other items, it is still the one refused, and none is made.
    let also = (other, Asked::Item(ItemChange::Level("2".to_string())));
    match refused(&mut h, vec![also.clone(), down]) {
        Failed::NotChanged { asked: 2, refused } => {
            assert_eq!(refused.len(), 1, "{refused:?}");
            assert_eq!((refused[0].at, refused[0].item), (1, root));
        }
        other => panic!("{other:?}"),
    }
    // The level it is at is no change, and another item is put at any level.
    taken(
        &mut h,
        vec![(root, Asked::Item(ItemChange::Level("2".to_string()))), also],
    );
}

// An item at fault has not ended, so an item only it depends on has a parent, as the one definition of an item at a root
// (`driver::parentless`, which the acts and `wait` share) has it. Fails where the items `wait` names at a root, kept as
// the works change, take a work at fault for one that ended.
#[test]
fn an_item_only_an_item_at_fault_depends_on_has_a_parent() {
    let mut h = H::new();
    let (only, _) = h.add(new_item("only", &[], "plain"));
    let (_, at_fault) = h.add(new_item("at fault", &[only], "plain"));
    lose_home(&mut h, only);
    super::attention::at_fault(&mut h, at_fault);
    // No work of this history has ended.
    let nodes: Vec<driver::Node<'_, ItemNumber, Option<&str>>> = (h.d().works())
        .map(|kept| {
            let item = kept.item;
            let root = kept.on.architect();
            (
                item.number,
                item.project.as_deref(),
                item.depends_on.as_slice(),
                false,
                root,
            )
        })
        .collect();
    let expected = driver::parentless(&nodes);
    assert_eq!(
        expected,
        Default::default(),
        "every item has a parent or stands at a root"
    );
    let kept: std::collections::BTreeSet<ItemNumber> =
        (h.d().parentless_items().into_iter()).map(|(item, _)| item).collect();
    assert_eq!(kept, expected);
}

// An item whose only parent has ended, as records made before acts were held to this keep it, comes to have one that has
// not: it stands at a root no longer. Its main dependency stays with the ended parent, so that nothing of its own
// changes. Fails where a dependency added does not have the item checked at a root again.
#[test]
fn an_item_with_an_ended_main_parent_leaves_the_root_as_another_comes_to_depend_on_it() {
    let mut h = H::new();
    let (item, _) = h.add(new_item("item", &[], "plain"));
    let (ended, ended_work) = h.add(new_item("ended", &[], "plain"));
    let todos = h.on(ended_work, Event::MergedOutside { pull: 1, why: None });
    h.released(todos);
    let home = h.homes[&item];
    let kept = [
        (ended, ItemChange::DependsOn(item)),
        (home, ItemChange::NoLongerDependsOn(item)),
    ];
    store::Storage::change(&mut h.db.open(), Time(h.clock), Some("Kept before."), &kept, &[], None)
        .expect("the store keeps the changes");
    h.reopen();
    let parentless =
        |h: &H| -> Vec<ItemNumber> { (h.d().parentless_items().into_iter()).map(|(item, _)| item).collect() };
    assert_eq!(parentless(&h), [item]);
    h.changes(vec![(home, Asked::Item(ItemChange::DependsOn(item)))])
        .expect("the home takes the item up again");
    assert_eq!(h.d().main_dependent(item), Some(ended), "the main dependency stays");
    assert_eq!(parentless(&h), Vec::<ItemNumber>::new());
}

// An item at fault has not ended, so one whose only parent has ended, as records made before acts were held to this keep
// it, stands at a root (`driver::parentless`). Fails where the items `wait` names at a root take it for one that ended,
// which an ended parent would keep from a root.
#[test]
fn an_item_at_fault_whose_only_parent_has_ended_is_at_a_root() {
    let mut h = H::new();
    let (item, at_fault) = h.add(new_item("item", &[], "plain"));
    let (ended, ended_work) = h.add(new_item("ended", &[], "plain"));
    let todos = h.on(ended_work, Event::MergedOutside { pull: 1, why: None });
    h.released(todos);
    let home = h.homes[&item];
    let kept = [
        (ended, ItemChange::DependsOn(item)),
        (home, ItemChange::NoLongerDependsOn(item)),
    ];
    store::Storage::change(&mut h.db.open(), Time(h.clock), Some("Kept before."), &kept, &[], None)
        .expect("the store keeps the changes");
    h.reopen();
    super::attention::at_fault(&mut h, at_fault);
    let parentless: Vec<ItemNumber> = (h.d().parentless_items().into_iter()).map(|(item, _)| item).collect();
    assert_eq!(parentless, [item]);
}

// The batch item is an item under the architect's root like any other. A project has one, which the engine finds by its
// flow.
#[test]
fn the_batch_item_stands_under_the_architect_and_a_project_has_one() {
    let mut batch = repo_flows::home();
    batch.name = "gather".into();
    batch.root = Some(flow::Root::Batch);
    for (_, text) in &mut batch.files {
        *text = text
            .replace("root = true", "root = 'batch'")
            .replace("name = \"home\"", "name = 'gather'");
    }
    let mut h = H::with(vec![batch]);
    let architect = the_root(&mut h, "keep");
    let make = |root| NewItem {
        root,
        under: if root { vec![] } else { vec![architect] },
        ..new_item("batches", &[], "gather")
    };
    assert_eq!(
        refused_add(&mut h, make(true)),
        Failed::NoPlace(Placing::NotARoot("gather".into()))
    );
    let (gather, work) = h.add(make(false));
    assert!(!h.d().work(work).unwrap().on.architect());
    assert_eq!(h.d().root_of(PROJECT), Some(architect));
    assert_eq!(h.d().root_for(PROJECT, flow::Root::Batch), Some(gather));
    assert_eq!(refused_add(&mut h, make(false)), has_root(gather));
    let (child, _) = h.add(NewItem {
        under: vec![architect],
        ..new_item("child", &[], "deliver")
    });
    assert_eq!(depends_on(&h, architect), [gather, child]);
    assert_eq!(h.d().project_order(PROJECT).len(), 2);
    assert!(h.d().parentless_items().is_empty());
}

// A cancelled batch item leaves its place to a new one, and does not come back beside it.
#[test]
fn a_cancelled_batch_item_can_be_replaced_and_then_not_reopened() {
    let mut batch = repo_flows::home();
    batch.name = "gather".into();
    batch.root = Some(flow::Root::Batch);
    for (_, text) in &mut batch.files {
        *text = text
            .replace("root = true", "root = 'batch'")
            .replace("name = \"home\"", "name = 'gather'");
    }
    let mut h = H::with(vec![batch]);
    let architect = the_root(&mut h, "keep");
    let make = || NewItem {
        root: false,
        under: vec![architect],
        ..new_item("batches", &[], "gather")
    };
    let (first, _) = h.add(make());
    let (_, todos) = h.changes(vec![(first, Asked::Cancel)]).expect("the item is cancelled");
    h.released(todos);
    assert_eq!(h.d().root_for(PROJECT, flow::Root::Batch), None);
    let (second, _) = h.add(make());
    assert_eq!(h.d().root_for(PROJECT, flow::Root::Batch), Some(second));
    let refused = h.changes(vec![(first, Asked::Reopen)]).expect_err("the place is taken");
    let place = format!("{:?}", has_root(second));
    assert!(format!("{refused:?}").contains(&place), "{refused:?}");
}
