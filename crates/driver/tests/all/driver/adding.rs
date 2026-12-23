//! Adding an item with its work: numbers, each refusal changing nothing, the work paused from its first entry with
//! its dependencies block and what people wrote for it first, and an add that a stop cuts short leaving all of it or
//! none.

use decide::FollowCause;
use driver::{MERGED, NewItem, WAITING};
use store::ItemChange;

use super::*;

#[test]
fn items_and_their_works_are_numbered_from_one_in_the_order_they_are_added() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "judged"));
    let (b, wb) = h.add(new_item("b", &[a], "short"));
    let (c, wc) = h.add(new_item("c", &[b, a], "plain"));
    // Each is added under a home of its own, added before it, and the first home stands under the root of the project,
    // added before it.
    assert_eq!((a, b, c), (ItemNumber(3), ItemNumber(5), ItemNumber(7)));
    assert_eq!((wa, wb, wc), (WorkNumber(3), WorkNumber(5), WorkNumber(7)));
    let shown: Vec<(WorkNumber, ItemNumber, &str, &str, Vec<ItemNumber>)> = (h.d().works())
        .map(|k| {
            let item = k.item;
            (
                k.head.number,
                k.head.item,
                k.head.flow.as_str(),
                item.title.as_str(),
                item.depends_on.clone(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            (
                WorkNumber(1),
                ItemNumber(1),
                support::HOME,
                "home",
                vec![ItemNumber(2), ItemNumber(4), ItemNumber(6)],
            ),
            (WorkNumber(2), ItemNumber(2), "deliver", "home", vec![a]),
            (wa, a, "judged", "a", vec![]),
            (WorkNumber(4), ItemNumber(4), "deliver", "home", vec![b]),
            (wb, b, "short", "b", vec![a]),
            (WorkNumber(6), ItemNumber(6), "deliver", "home", vec![c]),
            (wc, c, "plain", "c", vec![a, b]),
        ]
    );
    let kept = h.d().work(wb).expect("the work is there");
    assert_eq!(kept.flow.name, "short");
    assert!(h.d().work(WorkNumber(8)).is_none());
    assert!(h.d().view(WorkNumber(8)).is_none());
}

#[test]
fn an_item_keeps_the_level_it_is_added_at_when_the_driver_opens_again() {
    let mut h = H::new();
    let (_, easy) = h.add(new_item("a", &[], "judged"));
    let (_, hard) = h.add(NewItem {
        level: Some("3".to_string()),
        default_level: "3".to_string(),
        ..new_item("b", &[], "judged")
    });
    let level = |h: &H, work| h.d().work(work).expect("the work is there").item.level.clone();
    assert_eq!(level(&h, easy).as_deref(), Some("1"));
    assert_eq!(level(&h, hard).as_deref(), Some("3"));
    h.reopen();
    assert_eq!(level(&h, hard).as_deref(), Some("3"));
}

#[test]
fn an_item_added_with_follow_set_is_followed_from_its_first_entry_and_stays_so_when_the_driver_opens_again() {
    let mut h = H::new();
    let (_, plain) = h.add(new_item("a", &[], "judged"));
    let (_, followed) = h.add(NewItem {
        follow: true,
        ..new_item("b", &[], "judged")
    });
    let follow = |h: &H, work| {
        h.d()
            .work(work)
            .expect("the work is there")
            .work
            .records
            .follow()
            .cloned()
    };
    assert_eq!(follow(&h, plain), None, "an item added without follow is not followed");
    let kept = follow(&h, followed).expect("the item added with follow set is followed");
    assert!(kept.followed);
    assert_eq!(kept.cause, FollowCause::Added);
    assert_eq!(kept.baseline, None, "the whole text of an item added followed is new");
    h.reopen();
    assert_eq!(follow(&h, plain), None);
    assert_eq!(follow(&h, followed), Some(kept));
}

#[test]
fn an_item_put_at_another_level_keeps_it_when_the_driver_opens_again() {
    let mut h = H::new();
    let (item, work) = h.add(new_item("a", &[], "judged"));
    let level = |item: ItemNumber| vec![(item, driver::Asked::Item(ItemChange::Level("2".into())))];
    assert_eq!(h.changes(level(item)).map(|(changed, _)| changed), Ok(vec![true]));
    assert_eq!(
        h.changes(level(item)).map(|(changed, _)| changed),
        Ok(vec![false]),
        "it is at that level already"
    );
    assert_eq!(
        h.changes(level(ItemNumber(9))).map(|(changed, _)| changed),
        Err(Failed::NotChanged {
            asked: 1,
            refused: vec![driver::NotMade {
                at: 0,
                item: ItemNumber(9),
                why: driver::changes::Refused::NoSuchItem(ItemNumber(9)),
            }],
        })
    );
    let level = |h: &H| h.d().work(work).expect("the work is there").item.level.clone();
    assert_eq!(level(&h).as_deref(), Some("2"));
    h.reopen();
    assert_eq!(level(&h).as_deref(), Some("2"));
}

#[test]
fn an_item_depending_on_one_the_driver_does_not_have_is_refused_and_nothing_changes() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "judged"));
    let new = h.in_place(new_item("b", &[a, ItemNumber(7)], "judged"));
    let why = h.refused(|d, now| d.add(now, new, &work::Actor::Owner).map(drop));
    assert_eq!(why, Failed::NoSuchItem(ItemNumber(7)));
    // The home the refused item was to stand under is item 4, and the home of the next is item 5.
    assert_eq!(h.add(new_item("b", &[a], "judged")), (ItemNumber(6), WorkNumber(6)));
}

#[test]
fn an_item_whose_title_has_no_words_is_refused_and_nothing_changes() {
    let mut h = H::new();
    for title in ["", "  "] {
        let why = h.refused(|d, now| {
            d.add(now, new_item(title, &[], "judged"), &work::Actor::Owner)
                .map(drop)
        });
        assert_eq!(why, Failed::BlankTitle);
    }
}

#[test]
fn an_item_on_a_flow_the_driver_was_not_given_is_refused_and_nothing_changes() {
    let mut h = H::new();
    let why = h.refused(|d, now| d.add(now, new_item("a", &[], "nowhere"), &work::Actor::Owner).map(drop));
    assert_eq!(why, Failed::NoSuchFlow("nowhere".into()));
    assert_eq!(h.add(new_item("a", &[], "short")), (ItemNumber(3), WorkNumber(3)));
}

#[test]
fn a_first_write_the_flow_does_not_allow_is_refused_and_nothing_changes() {
    let mut h = H::new();
    h.add(new_item("a", &[], "judged"));
    let cases: Vec<(Vec<driver::FirstWrite>, engine::Refused)> = vec![
        (
            vec![first_write("request", None), first_write("nowhere", None)],
            engine::Refused::NoSuchBlock(block("nowhere")),
        ),
        (
            vec![first_write("text", None)],
            engine::Refused::NotTheirs {
                block: block("text"),
                by: Outsider::Person,
            },
        ),
        (
            vec![first_write("verdict", Some("maybe"))],
            engine::Refused::NotAValue {
                block: block("verdict"),
                value: "maybe".into(),
            },
        ),
        (
            vec![first_write("verdict", None)],
            engine::Refused::NoValue {
                block: block("verdict"),
            },
        ),
        (
            vec![first_write("request", Some("yes"))],
            engine::Refused::NotAChoice {
                block: block("request"),
            },
        ),
        // The block the driver writes is not people's to write.
        (
            vec![first_write("deps", Some("merged"))],
            engine::Refused::NotTheirs {
                block: block("deps"),
                by: Outsider::Person,
            },
        ),
    ];
    // The one home each of them is to stand under, item 4.
    let under = h.in_place(new_item("b", &[], "judged")).under;
    for (writes, refused) in cases {
        let new = NewItem {
            writes,
            under: under.clone(),
            ..new_item("b", &[], "judged")
        };
        let why = h.refused(|d, now| d.add(now, new, &work::Actor::Owner).map(drop));
        assert_eq!(refusal(why), refused);
    }
    assert_eq!(h.add(new_item("b", &[], "judged")), (ItemNumber(6), WorkNumber(6)));
}

// A work whose item is added outside the running scope begins nothing and is not paused: its first entry says that its
// item is outside the scope, the block of what it waits for comes next, and what people wrote follows, in order. Fails
// where a work added is paused, where its block of whether it runs is not its first entry, or where it begins.
#[test]
fn a_work_added_outside_the_scope_begins_nothing_and_holds_its_blocks_of_running_and_dependencies_and_the_first_writes()
{
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "judged"));
    let new = NewItem {
        writes: vec![first_write("request", None), first_write("verdict", Some("no"))],
        ..new_item("b", &[a], "judged")
    };
    let (_, wb) = h.add(new);
    // Nothing is to be done for a work outside the running scope.
    assert_eq!(h.d().pending(), vec![]);
    for (work, deps) in [(wa, MERGED), (wb, WAITING)] {
        let kept = h.d().work(work).expect("the work is there");
        let r = &kept.work.records;
        assert!(r.started.is_empty() && r.rounds.is_empty(), "work {} began", work.0);
        assert!(r.pauses.is_empty(), "work {} was paused", work.0);
        // Whether it runs is the first entry, the dependencies block the next.
        let (running, deps_write) = (&r.written[0], &r.written[1]);
        assert_eq!(running.block, block(driver::RUNNING));
        assert_eq!(running.by, Outsider::Outside);
        assert_eq!(running.value.as_deref(), Some(driver::OUT));
        assert_eq!(deps_write.block, block("deps"));
        assert_eq!(deps_write.by, Outsider::Outside);
        assert_eq!(deps_write.value.as_deref(), Some(deps));
        assert_eq!(h.dependencies(work).as_deref(), Some(deps));
        // With nothing written that runs its first cell, nothing is to be done: the work waits at the merge for a new
        // version of what runs it, which its owner may write; with the request written, it waits before its first cell
        // for its dependencies.
        if deps == MERGED {
            assert_eq!(h.decision(work), waits_for_what_runs_the_merge());
        } else {
            assert_eq!(h.decision(work), waits_for_dependencies("write"));
        }
    }
    // What people wrote first follows, in order.
    let kept = h.d().work(wb).expect("the work is there");
    let people: Vec<(&str, Option<&str>)> = (kept.work.records.written.iter())
        .filter(|w| w.by == Outsider::Person)
        .map(|w| (w.block.as_str(), w.value.as_deref()))
        .collect();
    assert_eq!(people, [("request", None), ("verdict", Some("no"))]);
    let request = (kept.work.records.written.iter())
        .find(|w| w.block == block("request"))
        .expect("written")
        .at;
    let content = kept.work.contents.get(&(block("request"), request));
    assert_eq!(
        content.map(|c| c.read().expect("the text is held")).as_deref(),
        Some("request, as first written")
    );
}

#[test]
fn a_work_added_takes_what_people_write_and_begins_only_once_let_on() {
    let mut h = H::new();
    let (_, w) = h.add(new_item("a", &[], "judged"));
    assert_eq!(h.on(w, wrote("request", Outsider::Person, None)), vec![]);
    let request = last_written(&h, w);
    assert_eq!(h.on(w, wrote("opinions", Outsider::Person, None)), vec![]);
    let opinions = last_written(&h, w);
    assert!(
        matches!(h.decision(w), Decision::Stopped { ref value, .. } if value == driver::OUT),
        "{:?}",
        h.decision(w)
    );
    let todos = h.let_on(w);
    let (run, ..) = h.round(w);
    assert_eq!(
        todos,
        vec![Todo {
            work: w,
            effect: Effect::Round {
                run,
                cell: "write".into(),
                number: 1,
                given: Given::Task,
            },
        }]
    );
    // Its first run starts from what people wrote while its item was outside the running scope.
    let kept = h.d().work(w).expect("the work is there");
    let started = (kept.work.records.started.iter())
        .find(|s| s.run == run)
        .expect("the run started");
    assert_eq!(started.basis.get(&block("request")), Some(&Some(request)));
    assert_eq!(started.basis.get(&block("opinions")), Some(&Some(opinions)));
}

/// What the store holds of the items and works, as a store opened anew reads it.
fn held(db: &Db) -> (Vec<store::Item>, Vec<store::WorkHead>) {
    let store = db.open();
    (
        store::Storage::items(&store).expect("the items are read"),
        store::Storage::works(&store).expect("the works are read"),
    )
}

#[test]
fn an_add_cut_short_at_any_call_of_the_store_leaves_all_of_it_or_none_and_the_work_never_runs_outside_the_scope() {
    // How many calls of the store an add makes.
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "short"));
    let unplaced = NewItem {
        writes: vec![first_write("request", None)],
        ..new_item("b", &[a], "judged")
    };
    // The home of the item is added before the store is armed: the add of the item alone is cut short.
    let new = h.in_place(unplaced.clone());
    h.arm(Plan::Never);
    h.add(new.clone());
    let n = h.ops().len();
    assert!(n >= 1);
    let mut wholes = 0;
    let mut nones = 0;
    for at in 1..=n {
        for die in [false, true] {
            let mut h = H::new();
            h.add(new_item("a", &[], "short"));
            let new = h.in_place(unplaced.clone());
            let before = held(&h.db);
            let plan = if die {
                Plan::DieAfter { n: at }
            } else {
                Plan::Fail {
                    op: None,
                    n: at,
                    on: false,
                }
            };
            h.arm(plan);
            let now = h.now();
            let outcome = h.try_add(now, new.clone());
            assert!(h.failed() || h.dead(), "the store was never cut short at the call {at}");
            let todos = h.reopen();
            assert_eq!(
                todos,
                vec![],
                "a work added outside the running scope has something to do"
            );
            let after = held(&h.db);
            if matches!(outcome, Outcome::Stopped { kept: true }) {
                assert_ne!(
                    after, before,
                    "the add was said to be kept, and the store does not hold it"
                );
            }
            if after == before {
                nones += 1;
                continue;
            }
            wholes += 1;
            // The root of the project, the home of a, a, the home of b and b.
            assert_eq!(
                after.0.len(),
                5,
                "the item is there without its work, or the reverse: {after:?}"
            );
            assert_eq!(
                after.1.len(),
                5,
                "the item is there without its work, or the reverse: {after:?}"
            );
            let w = WorkNumber(5);
            assert_eq!(h.decision(w), waits_for_dependencies("write"));
            assert_eq!(h.dependencies(w).as_deref(), Some(WAITING));
            let kept = h.d().work(w).expect("the work is there");
            assert_eq!(
                decide::stop_value(&kept.flow.flow, &kept.work.records).as_deref(),
                Some(driver::OUT)
            );
            let people = (kept.work.records.written.iter())
                .filter(|x| x.by == Outsider::Person)
                .count();
            assert_eq!(people, 1, "the first write is not kept with the work");
            assert!(
                kept.work.records.started.is_empty(),
                "the work ran though its item was never opened"
            );
        }
    }
    assert!(
        nones > 0 && wholes > 0,
        "the cuts left none {nones} times and all {wholes} times"
    );
}
