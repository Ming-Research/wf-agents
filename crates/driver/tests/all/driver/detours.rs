//! A main dependency that goes round: the item it is of reaches the item depended on through another item that depends
//! on it too and is of its project, so the two would stand beside one another under the same item in the tree while one
//! waits for the other. An act, an item added or changes asked together, is refused where it would leave one that did
//! not go round before, judged by what the whole act leaves, whether or not the driver holds acts to a number of
//! children; one that goes round already is left as it is.

use driver::{Asked, Detour, NewItem, NotMain};
use store::{ItemChange, Storage};

use super::*;

/// The main dependency of `of` that goes round `through`, which depends on `of` too.
fn detour(of: ItemNumber, main: ItemNumber, through: ItemNumber) -> Detour {
    Detour { of, main, through }
}

/// Why changes asked together are refused; the driver and the store are left as they were.
fn refused(h: &mut H, asked: Vec<(ItemNumber, Asked)>) -> Failed {
    h.refused(|driver, now| {
        driver
            .change(now, Some("why not"), &work::Actor::Owner, asked)
            .map(drop)
    })
}

/// An item no item stands over yet, which others are to depend on: a root of the tree, so that the first item that
/// depends on it is its main dependent and no home stands over it before.
fn leaf(h: &mut H, title: &str) -> ItemNumber {
    h.add(NewItem {
        root: true,
        ..new_item(title, &[], support::HOME)
    })
    .0
}

/// An item `x`, an item `z` depending on it and an item `y` added after them depending on `x`, and on `z` too where
/// `y_on_z`: `z` is the main dependency of `x`, being the first. Gives `(x, y, z)`.
fn items(h: &mut H, y_on_z: bool) -> (ItemNumber, ItemNumber, ItemNumber) {
    let x = leaf(h, "x");
    let (z, _) = h.add(new_item("z", &[x], "short"));
    let on: Vec<ItemNumber> = if y_on_z { vec![x, z] } else { vec![x] };
    let (y, _) = h.add(new_item("y", &on, "short"));
    (x, y, z)
}

#[test]
fn a_dependency_made_the_main_one_is_refused_where_its_item_reaches_the_item_through_another_naming_it() {
    let mut h = H::new();
    let (x, y, z) = items(&mut h, true);
    assert_eq!(
        refused(&mut h, vec![(y, Asked::Item(ItemChange::Main(x)))]),
        Failed::Detour(vec![detour(x, y, z)])
    );
    // The main dependency it is already is no change, and is not refused.
    let (changed, _) = h
        .changes(vec![(z, Asked::Item(ItemChange::Main(x)))])
        .expect("z is the main one");
    assert_eq!(changed, [false]);
}

#[test]
fn a_dependency_that_makes_the_main_one_go_round_is_refused_unless_the_main_one_is_moved_in_the_same_act() {
    let mut h = H::new();
    let x = leaf(&mut h, "x");
    let (z, _) = h.add(new_item("z", &[], "short"));
    // y depends on x and z, and is the main dependency of x, the only one that depends on it.
    let (y, _) = h.add(new_item("y", &[x, z], "short"));
    assert_eq!(h.d().main_dependent(x), Some(y));
    // z coming to depend on x leaves y reaching x through z.
    let depends = (z, Asked::Item(ItemChange::DependsOn(x)));
    assert_eq!(
        refused(&mut h, vec![depends.clone()]),
        Failed::Detour(vec![detour(x, y, z)])
    );
    // z cannot be made the main one before it depends on x, and made so after the dependency, both are made.
    let main = (z, Asked::Item(ItemChange::Main(x)));
    let first = refused(&mut h, vec![main.clone(), depends.clone()]);
    assert!(matches!(first, Failed::NotChanged { .. }), "{first:?}");
    let (changed, _) = h
        .changes(vec![depends, main])
        .expect("the dependency and the main one are made together");
    assert_eq!(changed, [true, true]);
    assert_eq!(h.d().main_dependent(x), Some(z));
    // z stands under its home, which it was added under before y depended on it.
    assert_eq!(h.d().main_dependent(z), h.homes.get(&z).copied());
}

#[test]
fn a_refusal_names_every_item_that_would_stand_wrong_and_the_driver_holds_no_limit_of_children() {
    let mut h = H::new();
    // Two items, each depended on by y, which depends on z, which comes to depend on both.
    let x1 = leaf(&mut h, "x1");
    let x2 = leaf(&mut h, "x2");
    let (z, _) = h.add(new_item("z", &[], "short"));
    let (y, _) = h.add(new_item("y", &[x1, x2, z], "short"));
    let asked = vec![
        (z, Asked::Item(ItemChange::DependsOn(x1))),
        (z, Asked::Item(ItemChange::DependsOn(x2))),
    ];
    assert_eq!(
        refused(&mut h, asked),
        Failed::Detour(vec![detour(x1, y, z), detour(x2, y, z)])
    );
}

#[test]
fn a_cancel_and_a_reopen_move_a_main_dependency_by_the_same_rule_and_are_never_refused_for_it() {
    let mut h = H::new();
    let (x, _, z) = items(&mut h, true);
    // Cancelled, z is still the main dependency of x: y, the only other, goes round it.
    let (_, todos) = h.changes(vec![(z, Asked::Cancel)]).expect("z is cancelled");
    h.released(todos);
    assert_eq!(h.d().main_dependent(x), Some(z));
    h.changes(vec![(z, Asked::Reopen)]).expect("z is reopened");
    assert_eq!(h.d().main_dependent(x), Some(z));
    // z stands under its home, which it was added under before y depended on it.
    assert_eq!(h.d().main_dependent(z), h.homes.get(&z).copied());
}

#[test]
fn an_item_that_ended_takes_the_main_dependency_that_another_item_goes_round_and_no_other_change() {
    let mut h = H::new();
    let x = leaf(&mut h, "x");
    let (z, _) = h.add(new_item("z", &[x], "short"));
    let (y, _) = h.add(new_item("y", &[x], "short"));
    // z ends, cancelled, and y is to depend on it: x is to stand under z, which can no more be changed.
    let (_, todos) = h.changes(vec![(z, Asked::Cancel)]).expect("z is cancelled");
    h.released(todos);
    assert_eq!(h.d().main_dependent(x), Some(y));
    let title = (z, Asked::Item(ItemChange::Title("again".into())));
    let failed = refused(&mut h, vec![title]);
    assert!(matches!(failed, Failed::NotChanged { .. }), "{failed:?}");
    let depends = (y, Asked::Item(ItemChange::DependsOn(z)));
    assert_eq!(
        refused(&mut h, vec![depends.clone()]),
        Failed::Detour(vec![detour(x, y, z)])
    );
    let main = (z, Asked::Item(ItemChange::Main(x)));
    let (changed, _) = h
        .changes(vec![depends, main])
        .expect("z, which ended, is made the main one");
    assert_eq!(changed, [true, true]);
    assert_eq!(h.d().main_dependent(x), Some(z));
}

#[test]
fn a_main_dependency_that_goes_round_already_is_kept_and_does_not_refuse_what_leaves_it_alone() {
    let mut h = H::new();
    let (x, y, z) = items(&mut h, false);
    // Behind the driver's back, as a store of an earlier version left it: y depends on z, and is the main one of x.
    h.reader
        .change(
            Time(h.clock + 1),
            Some("as it was"),
            &[(y, ItemChange::DependsOn(z)), (y, ItemChange::Main(x))],
            &[],
            None,
        )
        .expect("the store keeps it");
    // The checks hold that no call of the driver makes one go round: this one was made before it.
    h.going_round.borrow_mut().insert((x, y));
    h.reopen();
    assert_eq!(h.d().main_dependent(x), Some(y));
    let held = store::detours(
        &h.d().works().map(|k| k.item.clone()).collect::<Vec<_>>(),
        h.d().mains(),
    );
    assert_eq!(held, [detour(x, y, z)]);
    // Changes that leave it alone are made, and it is not moved.
    let (changed, _) = h
        .changes(vec![(z, Asked::Item(ItemChange::Title("again".into())))])
        .expect("an unrelated change is made");
    assert_eq!(changed, [true]);
    let (changed, _) = h
        .changes(vec![(y, Asked::Item(ItemChange::Main(x)))])
        .expect("what it is already is no change");
    assert_eq!(changed, [false]);
    assert_eq!(h.d().main_dependent(x), Some(y));
    // The dependency taken away, it goes to the item it went round.
    h.changes(vec![(y, Asked::Item(ItemChange::NoLongerDependsOn(x)))])
        .expect("the dependency is taken away");
    assert_eq!(h.d().main_dependent(x), Some(z));
}

#[test]
fn a_second_main_dependency_that_goes_round_is_refused_on_an_item_whose_main_one_goes_round_already() {
    let mut h = H::new();
    let (x, y, z) = items(&mut h, false);
    // As in the test above: y, which depends on z, is the main one of x, which it goes round; stored behind the driver.
    h.reader
        .change(
            Time(h.clock + 1),
            Some("as it was"),
            &[(y, ItemChange::DependsOn(z)), (y, ItemChange::Main(x))],
            &[],
            None,
        )
        .expect("the store keeps it");
    h.going_round.borrow_mut().insert((x, y));
    h.reopen();
    // An item added that depends on x and z is no main dependency, and the one that goes round already is not new: it
    // is added.
    let (w, _) = h.add(new_item("w", &[x, z], "short"));
    assert_eq!(h.d().main_dependent(x), Some(y));
    // w made the main one of x moves x from one item that goes round z to another: that is new, and is named alone.
    assert_eq!(
        refused(&mut h, vec![(w, Asked::Item(ItemChange::Main(x)))]),
        Failed::Detour(vec![detour(x, w, z)])
    );
    assert_eq!(h.d().main_dependent(x), Some(y));
}

#[test]
fn a_dependency_taken_away_in_the_act_that_makes_the_main_one_leaves_nothing_going_round_in_either_order() {
    for taken_first in [false, true] {
        let mut h = H::new();
        let (x, y, z) = items(&mut h, true);
        let main = (y, Asked::Item(ItemChange::Main(x)));
        let takes = (y, Asked::Item(ItemChange::NoLongerDependsOn(z)));
        // Alone, the main one is refused: y reaches x through z.
        assert_eq!(
            refused(&mut h, vec![main.clone()]),
            Failed::Detour(vec![detour(x, y, z)])
        );
        let asked = if taken_first {
            vec![takes, main]
        } else {
            vec![main, takes]
        };
        let (changed, _) = h
            .changes(asked)
            .expect("y no more reaches x through z, as the act leaves it");
        assert_eq!(changed, [true, true]);
        assert_eq!(h.d().main_dependent(x), Some(y), "taken first: {taken_first}");
    }
}

// The rule of the mains (module `mains` of the store): of an item not cancelled, a main dependency stays only while its
// item is not cancelled, or every item that depends on the item is; of a cancelled item, only while it is of the item's
// own project, or no item of its own project depends on it. A main dependency an act asks for is the one it leaves, or
// the act is refused (principle `nothing-passes-for-normal`): a change reported as made that the driver then does not
// show is not one.
#[test]
fn a_dependency_made_the_main_one_of_a_cancelled_item_beside_an_open_one_is_refused_naming_the_one_that_stands() {
    let mut h = H::new();
    let x = leaf(&mut h, "x");
    let (a, _) = h.add(new_item("a", &[x], "short"));
    let (b, _) = h.add(new_item("b", &[x], "short"));
    let (e, _) = h.add(new_item("e", &[x], "short"));
    let (_, todos) = h.changes(vec![(e, Asked::Cancel)]).expect("e is cancelled");
    h.released(todos);
    assert_eq!(h.d().main_dependent(x), Some(a));
    let not_main = |asked: ItemNumber| {
        Failed::NotMain(vec![NotMain {
            of: x,
            asked,
            instead: Some(a),
        }])
    };
    // e is cancelled, and a, which depends on x too, is not.
    let main_e = (e, Asked::Item(ItemChange::Main(x)));
    assert_eq!(refused(&mut h, vec![main_e]), not_main(e));
    // The act that cancels the item it asks for is refused alike, in either order.
    let main_b = (b, Asked::Item(ItemChange::Main(x)));
    let cancel_b = (b, Asked::Cancel);
    assert_eq!(refused(&mut h, vec![main_b.clone(), cancel_b.clone()]), not_main(b));
    assert_eq!(refused(&mut h, vec![cancel_b, main_b]), not_main(b));
    assert_eq!(h.d().main_dependent(x), Some(a));
}

#[test]
fn a_dependency_made_the_main_one_of_a_cancelled_item_stands_where_the_act_reopens_it_or_every_other_is_cancelled() {
    let mut h = H::new();
    let x = leaf(&mut h, "x");
    let (a, _) = h.add(new_item("a", &[x], "short"));
    let (e, _) = h.add(new_item("e", &[x], "short"));
    let (_, todos) = h.changes(vec![(e, Asked::Cancel)]).expect("e is cancelled");
    h.released(todos);
    // Reopened in the same act, e is not cancelled as the act leaves it: it is the main one.
    let (changed, _) = h
        .changes(vec![(e, Asked::Item(ItemChange::Main(x))), (e, Asked::Reopen)])
        .expect("e is made the main one and reopened");
    assert_eq!(changed, [true, true]);
    assert_eq!(h.d().main_dependent(x), Some(e));
    // With a cancelled too, and x, which no item that has not ended depends on then, no item that depends on x stands
    // beside e.
    let (_, todos) = h
        .changes(vec![(a, Asked::Cancel), (e, Asked::Cancel), (x, Asked::Cancel)])
        .expect("all three are cancelled");
    h.released(todos);
    let (changed, _) = h
        .changes(vec![(a, Asked::Item(ItemChange::Main(x)))])
        .expect("a is made the main one, every item that depends on x being cancelled");
    assert_eq!(changed, [true]);
    assert_eq!(h.d().main_dependent(x), Some(a));
}

// 2026-12-07: Whitefoot's cancelled #112 stood at Whitefoot's root, under Firn's open #118, though Whitefoot's
// cancelled #115 depended on it: #115 was cancelled first, which moved #112 under #118, and the cancel of #112 left it
// there. x, made with `leaf` so that no home stands over it and its reopen leaves it no parent it needs, is depended on
// by a of its project and f of another. a cancelled, x stands under f; x cancelled, under a, cancelled too; reopened,
// under f again. A main one asked of another project beside a of its own is refused while x is cancelled, also in the
// act that cancels it. Fails where a cancelled item is left under another project's item while one of its own depends
// on it, or the main one asked with the cancel is said to be the main one already.
#[test]
fn a_cancelled_item_stands_under_an_item_of_its_own_project_and_one_of_another_asked_beside_it_is_refused() {
    let mut h = H::new();
    let x = leaf(&mut h, "x");
    let (a, _) = h.add(new_item("a", &[x], "short"));
    let (f, _) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("f", &[x], "short")
    });
    assert_eq!(h.d().main_dependent(x), Some(a));
    let (_, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled");
    h.released(todos);
    assert_eq!(h.d().main_dependent(x), Some(f), "not cancelled first");
    let main_f = (f, Asked::Item(ItemChange::Main(x)));
    let not_main = || {
        Failed::NotMain(vec![NotMain {
            of: x,
            asked: f,
            instead: Some(a),
        }])
    };
    assert_eq!(refused(&mut h, vec![(x, Asked::Cancel), main_f.clone()]), not_main());
    let (_, todos) = h.changes(vec![(x, Asked::Cancel)]).expect("x is cancelled");
    h.released(todos);
    assert_eq!(h.d().main_dependent(x), Some(a), "its own project first");
    assert_eq!(refused(&mut h, vec![main_f]), not_main());
    h.changes(vec![(x, Asked::Reopen)]).expect("x is reopened");
    assert_eq!(h.d().main_dependent(x), Some(f), "not cancelled first again");
}

// A cancelled item that only an item of another project depends on stays under it, and an item of its own project that
// comes to depend on it takes the place: the main one asked again, of the other project, in the act that makes the
// dependency, is refused. Fails where the dependency made leaves the main one known, so that the act is taken and says
// the main one asked is the main one already while the store moves it.
#[test]
fn a_dependency_on_a_cancelled_item_made_by_an_item_of_its_own_project_takes_the_place_of_one_of_another() {
    let mut h = H::new();
    let x = leaf(&mut h, "x");
    let (f, _) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("f", &[x], "short")
    });
    let (b, _) = h.add(new_item("b", &[], "short"));
    let (_, todos) = h.changes(vec![(x, Asked::Cancel)]).expect("x is cancelled");
    h.released(todos);
    assert_eq!(
        h.d().main_dependent(x),
        Some(f),
        "none of its own project depends on it"
    );
    let depends = (b, Asked::Item(ItemChange::DependsOn(x)));
    let main_f = (f, Asked::Item(ItemChange::Main(x)));
    assert_eq!(
        refused(&mut h, vec![depends.clone(), main_f]),
        Failed::NotMain(vec![NotMain {
            of: x,
            asked: f,
            instead: Some(b),
        }])
    );
    h.changes(vec![depends]).expect("b depends on x");
    assert_eq!(h.d().main_dependent(x), Some(b));
}
