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

/// An item `title` that `first` stands over, an item added at once, so that `first` is the item's main dependent, as the
/// first that depends on it, and no home stands over it before: a project has one root, and every other item stands
/// under an item that depends on it. Gives the item and `first`, which depends on `first_depends_on` too, and on the item.
fn below(h: &mut H, title: &str, first: &str, first_depends_on: &[ItemNumber]) -> (ItemNumber, ItemNumber) {
    let (first, _) = h.add(new_item(first, first_depends_on, "short"));
    let (item, _) = h.add(NewItem {
        under: vec![first],
        ..new_item(title, &[], "short")
    });
    (item, first)
}

/// An item `x`, an item `z` depending on it and an item `y` added after them depending on `x`, and on `z` too where
/// `y_on_z`: `z` is the main dependency of `x`, being the first. Gives `(x, y, z)`.
fn items(h: &mut H, y_on_z: bool) -> (ItemNumber, ItemNumber, ItemNumber) {
    let (x, z) = below(h, "x", "z", &[]);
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
    let (z, _) = h.add(new_item("z", &[], "short"));
    // y depends on x and z, and is the main dependency of x, the only one that depends on it.
    let (x, y) = below(&mut h, "x", "y", &[z]);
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
    let (z, _) = h.add(new_item("z", &[], "short"));
    let (x1, y) = below(&mut h, "x1", "y", &[z]);
    let (x2, _) = h.add(NewItem {
        under: vec![y],
        ..new_item("x2", &[], "short")
    });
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
    let (x, z) = below(&mut h, "x", "z", &[]);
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
    let (x, a) = below(&mut h, "x", "a", &[]);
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
    let (x, a) = below(&mut h, "x", "a", &[]);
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
// cancelled #115 depended on it. A cancelled item stands under an item of its own project that depends on it, so a main
// one of another project asked in the act that cancels the item is refused, naming the one of its own project that the
// act leaves: the cancel can move the main one, and the main one before is no longer known to stand. x, made with
// `below` so that no home stands over it, is depended on first by a of its own project, which f of another project
// comes to depend on after it, and is made the main one. Fails where the main one asked with the cancel is said to be the main one already, or the cancelled x is left
// under f. Which item the store chooses, and when it moves it, is held by the tests of the store's module `mains`.
#[test]
fn a_main_dependency_of_another_project_asked_with_the_cancel_of_its_item_is_refused_beside_one_of_its_own() {
    let mut h = H::with(vec![short()]);
    // The calls that make the items are checked by other tests, and that a refusal leaves the driver and the store as
    // they were by the other tests of this module: the harness checks all the store holds once, after the refusal.
    h.checking = false;
    let (x, a) = below(&mut h, "x", "a", &[]);
    let (f, _) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("f", &[x], "short")
    });
    h.changes(vec![(f, Asked::Item(ItemChange::Main(x)))])
        .expect("f is made the main one, a not being cancelled");
    assert_eq!(h.d().main_dependent(x), Some(f), "asked for, and not cancelled");
    let asked = vec![(x, Asked::Cancel), (f, Asked::Item(ItemChange::Main(x)))];
    assert_eq!(
        h.changes(asked).expect_err("the act is refused"),
        Failed::NotMain(vec![NotMain {
            of: x,
            asked: f,
            instead: Some(a),
        }])
    );
    h.check();
}
