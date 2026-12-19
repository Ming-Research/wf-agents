//! A main dependency that goes round: the item it is of reaches the item depended on through another item that depends
//! on it too and is of its project, by way of items not cancelled, so the two would stand beside one another under the
//! same item in the tree while one waits for the other. The store moves one that goes round, unless the act chose it;
//! an act, an item added or changes asked together, is refused where it would leave one it chose going round, judged by
//! what the whole act leaves, whether or not the driver holds acts to a number of children.

use std::collections::BTreeSet;

use driver::changes::Refused;
use driver::{Asked, Detour, NewItem, NotMade, NotMain, Unchangeable};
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
fn a_dependency_that_makes_the_main_one_go_round_moves_it_to_the_item_it_goes_round() {
    let mut h = H::new();
    let (z, _) = h.add(new_item("z", &[], "short"));
    // y depends on x and z, and is the main dependency of x, the only one that depends on it.
    let (x, y) = below(&mut h, "x", "y", &[z]);
    assert_eq!(h.d().main_dependent(x), Some(y));
    // z coming to depend on x leaves y reaching x through z: the store moves x under z, and nothing is refused.
    let (changed, _) = h
        .changes(vec![(z, Asked::Item(ItemChange::DependsOn(x)))])
        .expect("the dependency is made and x stands under z");
    assert_eq!(changed, [true]);
    assert_eq!(h.d().main_dependent(x), Some(z));
    // z stands under its home, which it was added under before y depended on it.
    assert_eq!(h.d().main_dependent(z), h.homes.get(&z).copied());
    // The same main dependency asked for with the dependency, whichever order, is made as it was.
    let mut h = H::new();
    let (z, _) = h.add(new_item("z", &[], "short"));
    let (x, _) = below(&mut h, "x", "y", &[z]);
    let (changed, _) = h
        .changes(vec![
            (z, Asked::Item(ItemChange::DependsOn(x))),
            (z, Asked::Item(ItemChange::Main(x))),
        ])
        .expect("the dependency and the main one are made together");
    assert_eq!(changed, [true, true]);
    assert_eq!(h.d().main_dependent(x), Some(z));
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
    // y is the main dependency of both, and is asked to stay, as the store would otherwise move each under z.
    let asked = vec![
        (z, Asked::Item(ItemChange::DependsOn(x1))),
        (z, Asked::Item(ItemChange::DependsOn(x2))),
        (y, Asked::Item(ItemChange::Main(x1))),
        (y, Asked::Item(ItemChange::Main(x2))),
    ];
    assert_eq!(
        refused(&mut h, asked),
        Failed::Detour(vec![detour(x1, y, z), detour(x2, y, z)])
    );
}

#[test]
fn an_item_that_ended_takes_the_main_dependency_only_beside_no_item_that_has_not_and_no_other_change() {
    let mut h = H::new();
    let (x, z) = below(&mut h, "x", "z", &[]);
    let (y, _) = h.add(new_item("y", &[x], "short"));
    // z ends, cancelled, and y is to depend on it: x stands under y, which is not cancelled, and z is changed no more.
    let (_, todos) = h.changes(vec![(z, Asked::Cancel)]).expect("z is cancelled");
    h.released(todos);
    assert_eq!(h.d().main_dependent(x), Some(y));
    let title = (z, Asked::Item(ItemChange::Title("again".into())));
    let failed = refused(&mut h, vec![title]);
    assert!(matches!(failed, Failed::NotChanged { .. }), "{failed:?}");
    // y reaches x through z, which is cancelled and so no way: y goes round nothing, and the dependency is made.
    let (changed, _) = h
        .changes(vec![(y, Asked::Item(ItemChange::DependsOn(z)))])
        .expect("y depends on z, which is cancelled");
    assert_eq!(changed, [true]);
    assert_eq!(h.d().main_dependent(x), Some(y));
    // z, cancelled, takes no main dependency of x beside y, which is not.
    let main = (z, Asked::Item(ItemChange::Main(x)));
    assert_eq!(
        refused(&mut h, vec![main]),
        Failed::NotMain(vec![NotMain {
            of: x,
            asked: z,
            instead: Some(y),
        }])
    );
}

#[test]
fn a_main_dependency_that_goes_round_already_is_moved_by_the_next_write_and_asked_for_again_is_refused() {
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
        &BTreeSet::new(),
        h.d().mains(),
    );
    assert_eq!(held, [detour(x, y, z)]);
    // A change that leaves it alone is made, and the store moves it, to the item it goes round, as it settles all.
    let (changed, _) = h
        .changes(vec![(z, Asked::Item(ItemChange::Title("again".into())))])
        .expect("an unrelated change is made");
    assert_eq!(changed, [true]);
    assert_eq!(h.d().main_dependent(x), Some(z));
    // Asked for again, it goes round, and is refused.
    assert_eq!(
        refused(&mut h, vec![(y, Asked::Item(ItemChange::Main(x)))]),
        Failed::Detour(vec![detour(x, y, z)])
    );
    assert_eq!(h.d().main_dependent(x), Some(z));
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

// The rule of the mains (module `mains` of the store): a main dependency stays only while no dependency that goes round
// no other comes before it, of an item of the item's own project first and then of one not cancelled, whether the item
// is cancelled or not. A main dependency an act asks for is the one it leaves, or the act is refused (principle
// `nothing-passes-for-normal`): a change reported as made that the driver then does not show is not one.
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
// cancelled #115 depended on it; and 2026-12-19 Halo-wf's #264 stood under Firn-wf's #265 as a root of its own project,
// though Halo-wf's root #956 depended on it. An item stands under an item of its own project that depends on it, so a
// main one of another project asked for, alone or in the act that cancels the item, is refused, naming the one of its
// own project that the act leaves. x, made with `below` so that no home stands over it, is depended on first by a of
// its own project, which f of another project comes to depend on after it. Fails where the main one asked is said to be
// the main one already, or x is left under f. Which item the store chooses, and when it moves it, is held by the tests
// of the store's module `mains`.
#[test]
fn a_main_dependency_of_another_project_asked_for_is_refused_beside_one_of_its_own() {
    let mut h = H::with(vec![short()]);
    // The calls that make the items are checked by other tests, and that a refusal leaves the driver and the store as
    // they were by the other tests of this module: the harness checks all the store holds once, after the refusal.
    h.checking = false;
    let (x, a) = below(&mut h, "x", "a", &[]);
    let (f, _) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("f", &[x], "short")
    });
    assert_eq!(
        h.d().main_dependent(x),
        Some(a),
        "f depends on x after a, and a is of its project"
    );
    let not_main = Failed::NotMain(vec![NotMain {
        of: x,
        asked: f,
        instead: Some(a),
    }]);
    let main_f = (f, Asked::Item(ItemChange::Main(x)));
    assert_eq!(refused(&mut h, vec![main_f.clone()]), not_main.clone());
    assert_eq!(
        refused(&mut h, vec![(x, Asked::Cancel), main_f]),
        not_main,
        "the cancel moves nothing: x is under a of its own project cancelled or not"
    );
    assert_eq!(h.d().main_dependent(x), Some(a));
    h.check();
}

// A cancelled item is no step of a way between two items: it waits for nothing and nothing waits for it, so an item that
// reaches the item depended on only through it stands beside it where it stands. 2026-12-15: Whitefoot's open #1013
// stood under its cancelled #1150, which #919 depended on and #919 depended on #1013 too: #919 went round #1150, so #1150
// was the main dependency of #1013 and stayed it once cancelled. x is #1013, y #919 and z #1150. Fails where the main
// dependency of x stays z, the cancelled one, though y, which is not cancelled, depends on x.
#[test]
fn an_item_cancelled_is_not_a_way_and_the_item_it_stood_over_moves_under_one_that_is_not_cancelled() {
    let mut h = H::new();
    let (x, y) = below(&mut h, "x", "y", &[]);
    let (z, _) = h.add(new_item("z", &[x], "short"));
    // y depends on z too, which depends on x: y goes round z, so z is made the main one of x in the same act.
    let (changed, _) = h
        .changes(vec![
            (y, Asked::Item(ItemChange::DependsOn(z))),
            (z, Asked::Item(ItemChange::Main(x))),
        ])
        .expect("y goes round z, and z is made the main one");
    assert_eq!(changed, [true, true]);
    assert_eq!(h.d().main_dependent(x), Some(z));
    let (_, todos) = h.changes(vec![(z, Asked::Cancel)]).expect("z is cancelled");
    h.released(todos);
    assert_eq!(h.d().main_dependent(x), Some(y));
}

// The same cancelled item opened again is a way again, and the main dependency of x, y, goes round z once more: the
// store moves it back to z by the rule that moved it to y at the cancel, and the reopen is not refused for how the tree
// is drawn. Fails where the cancel does not move it to y, or the reopen is refused or leaves y, which goes round z.
#[test]
fn an_item_reopened_takes_back_the_main_dependency_from_one_that_goes_round_it_and_is_not_refused_for_it() {
    let mut h = H::new();
    let (x, y) = below(&mut h, "x", "y", &[]);
    let (z, _) = h.add(new_item("z", &[x], "short"));
    h.changes(vec![
        (y, Asked::Item(ItemChange::DependsOn(z))),
        (z, Asked::Item(ItemChange::Main(x))),
    ])
    .expect("y goes round z, and z is made the main one");
    let (_, todos) = h.changes(vec![(z, Asked::Cancel)]).expect("z is cancelled");
    h.released(todos);
    assert_eq!(h.d().main_dependent(x), Some(y));
    h.changes(vec![(z, Asked::Reopen)])
        .expect("z is reopened, whichever way x is drawn");
    assert_eq!(h.d().main_dependent(x), Some(z));
    // z stands under its home, which it was added under before y depended on it.
    assert_eq!(h.d().main_dependent(z), h.homes.get(&z).copied());
}

// 2026-12-02 and 2026-12-10: an item that depends on t and reaches it again through a cancelled item, whose dependency
// on t stays, was refused as going round the cancelled one, which no act could change then. t is depended on by the
// cancelled c, which p depends on, and by m, which comes to depend on p. Fails where m coming to depend on p is refused.
#[test]
fn an_item_may_come_to_depend_on_an_item_that_reaches_the_one_it_depends_on_only_through_a_cancelled_one() {
    let mut h = H::new();
    let (t, c) = below(&mut h, "t", "c", &[]);
    let (p, _) = h.add(new_item("p", &[c], "short"));
    let (m, _) = h.add(new_item("m", &[t], "short"));
    let (_, todos) = h.changes(vec![(c, Asked::Cancel)]).expect("c is cancelled");
    h.released(todos);
    assert_eq!(h.d().main_dependent(t), Some(m));
    let (changed, _) = h
        .changes(vec![(m, Asked::Item(ItemChange::DependsOn(p)))])
        .expect("m reaches c only through p, and c is cancelled");
    assert_eq!(changed, [true]);
    assert_eq!(h.d().main_dependent(t), Some(m));
}

// An item is cancelled for its main dependency from the cancel of its work, whether or not a round of the work is still
// under way: the store reads the cancel that stands, and the driver, which holds an act to what the store leaves, must
// read it the same way. x has no item to wait for, so its round begins at once, and it is cancelled before the round
// ends: its work has not ended while its item is cancelled. An item stands under a dependent of its own project before
// one of another, so f of another project is refused as the main one of x, beside a of x's own project. Fails
// where the act is made and said to have changed the main one, and the store leaves a, because the driver judged x by
// how its work stands and not by its cancel.
#[test]
fn a_dependency_of_another_project_made_the_main_one_of_an_item_cancelled_with_its_round_under_way_is_refused() {
    let mut h = H::with(vec![short()]);
    h.checking = false;
    let (x, a) = below(&mut h, "x", "a", &[]);
    let (f, _) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("f", &[x], "short")
    });
    let work = h
        .d()
        .works()
        .find(|k| k.item.number == x)
        .expect("x has a work")
        .head
        .number;
    assert_eq!(rounds(&h.let_on(work)).len(), 1, "the round of x begins");
    // The round is not stopped yet, so the work has not ended, and nothing is released.
    h.changes(vec![(x, Asked::Cancel)]).expect("x is cancelled");
    assert_eq!(h.d().main_dependent(x), Some(a));
    let main_f = (f, Asked::Item(ItemChange::Main(x)));
    assert_eq!(
        refused(&mut h, vec![main_f]),
        Failed::NotMain(vec![NotMain {
            of: x,
            asked: f,
            instead: Some(a),
        }])
    );
    // The work has not ended, so the item is not reopened, which the cancel that stands does not change.
    assert_eq!(
        refused(&mut h, vec![(x, Asked::Reopen)]),
        Failed::NotChanged {
            asked: 1,
            refused: vec![NotMade {
                at: 0,
                item: x,
                why: Refused::Unchangeable(Unchangeable::NotCancelled),
            }],
        }
    );
    assert_eq!(h.d().main_dependent(x), Some(a));
    h.check();
}
