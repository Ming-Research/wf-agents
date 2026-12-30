//! The lots of a project: as many works as the project's declaration lets be checked and merged together take the turn
//! together, the list of them written into each; a work that comes to want the turn while a lot holds it waits; a work
//! that leaves a lot without landing has the lot made anew of those that stay and the works that have waited longest,
//! and the new list stops the engine's acts under way for the old one, which begin again; a work whose check left its
//! lot is listed again only once no work of that lot holds the turn; a driver opened again gives the same lot; and the
//! works of a lot check together: a check that is to run again while another work of the lot is past its own has the
//! list written anew, which checks every work of it again, and a work that stays paused gives way.

use std::collections::BTreeSet;

use decide::{BlockId, End, Holder};
use driver::changes::Refused;
use driver::{Asked, NewItem, NotMade, Unchangeable};
use flow::{Compiled, Source, compile};
use store::{DeclarationReading, OnRestart};

use super::test_times::ENGINE;
use super::*;

/// The block of the lot, which the driver writes.
const LOT: &str = "lot";

/// The source of a datum written from outside into one work at a time, which the check of [`lots_flow_watching`]
/// watches: no source the engine fills, so that only the test writes it.
const NOTICE: &str = "notice";

/// A check of what main says and of the lot, the engine's act, which takes the turn and writes a verdict; and the merge,
/// the engine's act too, which takes the turn, runs once the verdict is yes and is the last cell. The work's item runs
/// as the block of the running scope says, as in every flow of the repository, so that closing an item reaches the
/// queue.
pub(super) fn lots_flow() -> Compiled {
    lots_flow_watching(false)
}

/// As [`lots_flow`], where `notice` says that the check watches besides a datum written from outside into one work at a
/// time, as the engine writes whether the owner answered the work's questions.
fn lots_flow_watching(notice: bool) -> Compiled {
    let flow = r#"
        name = "lots"
        order = ["check", "land"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let check = format!(
        r#"
        title = "Check"
        kind = "engine"
        act = "check"
        takes_turn = true
        watches = ["main", "lot"{notice}]
        outputs = ["verdict"]
    "#,
        notice = if notice { r#", "notice""# } else { "" }
    );
    let land = r#"
        title = "Land"
        kind = "engine"
        act = "merge"
        takes_turn = true
        requires = { verdict = "yes" }
        watches = ["verdict"]
        outputs = ["merged"]
    "#;
    let mut parts = vec![
        ("blocks/main.toml", "from = \"main\"\n"),
        (
            "blocks/lot.toml",
            "from = \"lot\"\nstops_acts = true\nwrites = { text = \"Together: {works}.\", between = \", \" }\n",
        ),
        ("blocks/verdict.toml", "values = [\"yes\", \"held\"]\n"),
        ("blocks/merged.toml", "shown = true\n"),
        RUNNING_BLOCK,
    ];
    if notice {
        parts.push(("blocks/notice.toml", "from = \"notice\"\n"));
    }
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("check", check.as_str()), ("land", land)]),
        files: beside_with(&parts),
    };
    let mut has = has();
    has.sources.insert(driver::lot::LOT.to_string());
    if notice {
        has.sources.insert(NOTICE.to_string());
    }
    has.acts.insert("check".to_string());
    compile(&source, &has).expect("the flow compiles")
}

/// As [`lots_flow`], with an agent's cell before the check that mends the work as a note of the owner's asks, and whose
/// output the check watches: a work sent back to it leaves the cells of the turn, and comes to the check again once it
/// has mended.
fn mending_flow() -> Compiled {
    let flow = r#"
        name = "lots"
        order = ["mend", "check", "land"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let mend = r#"
        title = "Mend"
        kind = "agent"
        line = "main"
        task = "Mend what the note asks."
        watches = ["note"]
        outputs = ["mended"]

        [kinds]
        note = "last_and_latest"
    "#;
    let check = r#"
        title = "Check"
        kind = "engine"
        act = "check"
        takes_turn = true
        watches = ["main", "lot", "mended"]
        outputs = ["verdict"]
    "#;
    let land = r#"
        title = "Land"
        kind = "engine"
        act = "merge"
        takes_turn = true
        requires = { verdict = "yes" }
        watches = ["verdict"]
        outputs = ["merged"]
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/note.toml", "from = \"owner\"\n"),
        ("blocks/mended.toml", ""),
        ("blocks/main.toml", "from = \"main\"\n"),
        (
            "blocks/lot.toml",
            "from = \"lot\"\nstops_acts = true\nwrites = { text = \"Together: {works}.\", between = \", \" }\n",
        ),
        ("blocks/verdict.toml", "values = [\"yes\", \"held\"]\n"),
        ("blocks/merged.toml", "shown = true\n"),
        RUNNING_BLOCK,
    ];
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("mend", mend), ("check", check), ("land", land)]),
        files: beside_with(&parts),
    };
    let mut has = has();
    has.sources.insert(driver::lot::LOT.to_string());
    has.acts.insert("check".to_string());
    compile(&source, &has).expect("the flow compiles")
}

/// The project's declaration, read usable, lets as many as `most` works be in one lot.
pub(super) fn declare(h: &mut H, most: usize) {
    let text = format!(
        "{}\n[pull_request]\nmerge_method = \"merge\"\ndelete_branch = true\nlot_most = {most}\n",
        include_str!("../../../../flow/tests/declaration/wf-agents.toml")
    );
    let read = DeclarationReading {
        project: PROJECT.to_string(),
        commit: "aaaaaaa".to_string(),
        text: Some(text),
        unusable: None,
        start: true,
    };
    let now = h.now();
    h.dm()
        .keep_declaration(now, ENGINE, &read)
        .expect("the reading is kept");
}

/// A driver whose project lets `most` works be in a lot, with these works let on, each of the flow, and main said to
/// have moved, which makes each due to check at once. Gives the driver, the items and works, and what moving main gave.
fn due(works: usize, most: usize) -> (H, Vec<(ItemNumber, WorkNumber)>, Vec<Todo>) {
    due_in(lots_flow(), works, most)
}

/// As [`due`], the works of this flow.
fn due_in(flow: Compiled, works: usize, most: usize) -> (H, Vec<(ItemNumber, WorkNumber)>, Vec<Todo>) {
    let mut h = H::with_slots(vec![flow], 8);
    declare(&mut h, most);
    let added = (0..works)
        .map(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "lots")))
        .collect();
    let todos = h.outside("main", "Main is at 1.");
    (h, added, todos)
}

/// What the driver writes into a work of a lot of these works.
pub(super) fn listed(works: &[WorkNumber]) -> String {
    let names: Vec<String> = works.iter().map(WorkNumber::to_string).collect();
    format!("Together: {}.", names.join(", "))
}

/// Each version of the lot written into the work, in order.
pub(super) fn lists(h: &H, work: WorkNumber) -> Vec<String> {
    let kept = h.d().work(work).expect("the work is held");
    let block: BlockId = LOT.into();
    (kept.work.records.written.iter())
        .filter(|written| written.block == block)
        .map(|written| {
            kept.work.contents[&(block.clone(), written.at)]
                .read()
                .expect("the text is held")
                .to_string()
        })
        .collect()
}

/// The rounds begun among what is to be done, each by its work and its cell.
pub(super) fn begun(todos: &[Todo]) -> Vec<(WorkNumber, &str)> {
    (todos.iter())
        .filter_map(|todo| match &todo.effect {
            Effect::Round { cell, .. } => Some((todo.work, cell.0.as_str())),
            _ => None,
        })
        .collect()
}

/// The works whose round under way is to be stopped, among what is to be done.
fn stopped(todos: &[Todo]) -> Vec<WorkNumber> {
    (todos.iter())
        .filter(|todo| matches!(todo.effect, Effect::Stop { .. }))
        .map(|todo| todo.work)
        .collect()
}

#[test]
fn a_new_main_stops_the_running_checks_without_giving_the_turn_to_the_next_lot() {
    let mut h = H::with_slots(vec![lots_flow()], 3);
    // This case checks the stop and restart effects directly. The harness need not read back every work after each event.
    h.checking = false;
    declare(&mut h, 2);
    let (root, _) = h.add(H::root_new(PROJECT));
    let [a, b, c] = ["first", "second", "waiting"].map(|title| {
        h.add_let_on(NewItem {
            under: vec![root],
            ..new_item(title, &[], "lots")
        })
        .1
    });
    let todos = h.outside("main", "Main is at 1.");
    assert_eq!(begun_sorted(&todos), [(a, "check"), (b, "check")]);
    adopt_main(&mut h, a, "Main is at 1.");
    adopt_main(&mut h, b, "Main is at 1.");
    assert!(stopped(&h.outside("main", "Main is at 1.")).is_empty());
    let runs = [a, b].map(|work| check_runs(&h, work)[0]);
    let now = h.now();
    h.dm().main_unreadable(now, PROJECT, "Host unreachable");
    for (work, run) in [a, b].into_iter().zip(runs) {
        let kept = h.d().work(work).expect("the work is held");
        assert!(kept.work.records.run_open(run));
        assert_eq!(kept.work.records.run_under_way(&"check".into()), Some(run));
        assert_eq!(lists(&h, work), [listed(&[a, b])]);
    }
    assert!(stopped(&h.d().pending()).is_empty());

    let todos = h.outside("main", "Main is at 2.");
    let mut stops = stopped(&todos);
    stops.sort();
    assert_eq!(stops, [a, b]);
    assert!(begun(&todos).is_empty());
    assert!(stopped(&h.outside("main", "Main is at 2.")).is_empty());

    let old = check_runs(&h, a)[0];
    let spent = h.spent();
    let late = h.on(
        a,
        Event::Returned {
            run: old,
            came: support::hands_in(&[("verdict", Some("yes"))]),
            spent,
        },
    );
    assert!(begun(&late).is_empty(), "an old pass cannot start the merge");
    assert_eq!(begun_sorted(&h.stops(b)), [(a, "check"), (b, "check")]);
    assert_eq!(lists(&h, a).last(), Some(&listed(&[a, b])));
    assert_eq!(lists(&h, b).last(), Some(&listed(&[a, b])));
    assert!(check_runs(&h, c).is_empty());
}

fn adopt_main(h: &mut H, work: WorkNumber, content: &str) -> Vec<Todo> {
    let run = *check_runs(h, work).last().expect("the check has begun");
    h.on(
        work,
        Event::AdoptedMain {
            run,
            round: 1,
            block: "main".into(),
            content: content.to_string(),
        },
    )
}

#[test]
fn a_check_still_preparing_can_adopt_the_new_main_and_finish_in_its_original_run() {
    let (mut h, added, _) = due(1, 1);
    let work = added[0].1;
    let original = check_runs(&h, work);
    assert!(stopped(&h.outside("main", "Main is at 2.")).is_empty());
    assert!(stopped(&adopt_main(&mut h, work, "Main is at 2.")).is_empty());
    assert_eq!(check_runs(&h, work), original);
    assert_eq!(lists(&h, work), [listed(&[work])]);
    assert_eq!(begun(&checked(&mut h, work, "yes", None)), [(work, "land")]);
}

#[test]
fn only_a_check_that_adopted_old_main_is_stopped() {
    let (mut h, added, _) = due(1, 1);
    let a = added[0].1;
    assert!(stopped(&h.outside("main", "Main is at 2.")).is_empty());
    let run = check_runs(&h, a)[0];
    h.on(
        a,
        Event::WroteForRound {
            value: None,
            run,
            block: "main".into(),
            content: "Main is at 2.".to_string(),
        },
    );
    assert!(
        stopped(&h.outside("main", "Main is at 3.")).is_empty(),
        "being told a head is not adopting it"
    );
    assert!(stopped(&adopt_main(&mut h, a, "Main is at 1.")).contains(&a));
    assert!(stopped(&h.outside("main", "Main is at 4.")).is_empty());
    assert_eq!(begun(&h.stops(a)), [(a, "check")]);
    assert!(stopped(&adopt_main(&mut h, a, "Main is at 4.")).is_empty());
    assert!(stopped(&adopt_main(&mut h, a, "Main is at 4.")).is_empty());
    let kept = h.d().work(a).expect("the work is held");
    let run = *check_runs(&h, a).last().expect("the replacement check has begun");
    assert_eq!(kept.work.records.put_in_of(run).len(), 1);
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    assert!(stopped(&h.outside("main", "Main is at 5.")).is_empty());
}

/// The work that has the turn the work's next round waits for, where the engine holds that round back for it.
pub(super) fn kept_from(h: &H, work: WorkNumber) -> Option<WorkNumber> {
    match h.d().held(work) {
        Some(Holder::Turn(turn)) => Some(WorkNumber(turn.holder)),
        _ => None,
    }
}

/// The engine's pause of the work, as after a round of it that failed; gives what is to be done.
pub(super) fn pauses(h: &mut H, work: WorkNumber) -> Vec<Todo> {
    h.on(
        work,
        Event::Paused {
            by: Pauser::Engine,
            why: Some("A round of it failed.".to_string()),
            waits_for: Vec::new(),
            batch: None,
        },
    )
}

/// The work's check finds the work passes, held, or held and waiting for a list of its own.
fn checked(h: &mut H, work: WorkNumber, verdict: &str, waits_for: Option<&str>) -> Vec<Todo> {
    let came = Came {
        waits_for: waits_for.map(BlockId::from),
        ..support::hands_in(&[("verdict", Some(verdict))])
    };
    h.returns(work, came)
}

/// The round of the work under way fails in passing; gives the wait after which it is tried again, which the engine
/// makes as a call of the round's run.
fn fails(h: &mut H, work: WorkNumber) -> HaltId {
    let todos = super::outage::fails(h, work, decide::run::Failure::Passing, None);
    let waits: Vec<HaltId> = (todos.iter())
        .filter_map(|todo| match &todo.effect {
            Effect::Halt { halt, .. } if todo.work == work => Some(*halt),
            _ => None,
        })
        .collect();
    assert_eq!(waits.len(), 1, "one wait is made: {todos:?}");
    waits[0]
}

/// The runs of the work's check, in the order they began.
fn check_runs(h: &H, work: WorkNumber) -> Vec<RunId> {
    let kept = h.d().work(work).expect("the work is held");
    (kept.work.records.started.iter())
        .filter(|started| started.cell.0 == "check")
        .map(|started| started.run)
        .collect()
}

/// The rounds begun among what is to be done, in the order of their works' numbers.
fn begun_sorted(todos: &[Todo]) -> Vec<(WorkNumber, &str)> {
    let mut begun = begun(todos);
    begun.sort();
    begun
}

/// Why a cancel of the item, asked alone, is refused; the driver and the store are left as they were.
fn cancel_refused(h: &mut H, item: ItemNumber) -> Failed {
    h.refused(|driver, now| {
        (driver.change(now, Some("why not"), &work::Actor::Owner, vec![(item, Asked::Cancel)])).map(drop)
    })
}

/// The merge request a round of the work's merge sends.
fn sent() -> Event {
    Event::MergeSent {
        pull: 7,
        checked: "c0ffee".to_string(),
    }
}

// A work with a merge request that has no answer may be on main already, so no other work is checked beside it: it is
// listed alone though two others want the turn and the lot has room, and the others take the turn after it. Fails where
// it is listed with them.
#[test]
fn a_work_with_an_unanswered_merge_request_takes_the_turn_alone() {
    let mut h = H::with_slots(vec![lots_flow()], 8);
    declare(&mut h, 3);
    let added: Vec<_> = (0..3)
        .map(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "lots")))
        .collect();
    let [a, b, c] = [added[0].1, added[1].1, added[2].1];
    h.on(a, sent());
    let todos = h.outside("main", "Main is at 1.");
    assert_eq!(begun(&todos), [(a, "check")]);
    assert_eq!(lists(&h, a), [listed(&[a])]);
    assert_eq!(kept_from(&h, b), Some(a));
    checked(&mut h, a, "yes", None);
    let todos = h.hands_in(a, &[("merged", None)]);
    assert_eq!(begun_sorted(&todos), [(b, "check"), (c, "check")]);
    assert_eq!(lists(&h, b), [listed(&[b, c])]);
}

// The whole lot sent its requests and its one push landed with the answer lost: each merge round failed in passing, main
// moved, and the check, which passes a work main holds, lets each merge settle it. Every work ends as merged, one paused
// meanwhile too, once it is let on. Fails where a work of the lot is left waiting for the others.
#[test]
fn every_work_of_a_lot_whose_push_landed_with_its_answer_lost_ends_as_merged() {
    let (mut h, added, _) = due(2, 2);
    let works = [added[0].1, added[1].1];
    for work in works {
        checked(&mut h, work, "yes", None);
        h.on(work, sent());
    }
    let waits = works.map(|work| fails(&mut h, work));
    let last = works[1];
    h.outside("main", "Main is at 2.");
    for work in works {
        // The last is paused before it goes on, and is let on.
        if work == last {
            pauses(&mut h, last);
            h.let_on(last);
        }
        checked(&mut h, work, "yes", None);
    }
    // Each merge's wait ends, its round begins again, and it learns that main holds its commit.
    for (work, wait) in works.into_iter().zip(waits) {
        assert_eq!(begun(&h.answer(work, wait)), [(work, "land")], "{work}");
        h.on(
            work,
            Event::MergeSettled {
                pull: 7,
                checked: "c0ffee".to_string(),
                landed: true,
            },
        );
        // A merge round still under way once its request is settled hands in what it merged.
        if h.decision(work) != Decision::Ended(End::Merged) {
            h.hands_in(work, &[("merged", None)]);
        }
    }
    for work in works {
        assert_eq!(h.decision(work), Decision::Ended(End::Merged), "{work}");
    }
}

// With three works let be in a lot and four due to check at once, the three that have wanted the turn longest, the
// lower number first at one time, are given it together, the same list written into each, in their order; the fourth
// waits for the first of them that has not merged, the page naming to it the works of the lot that have not ended. Fails
// where a fourth is let in, a work of the lot is told another list or none, or the fourth is said to wait for a work, or
// shown a lot holding one, that has merged.
#[test]
fn the_works_that_have_wanted_the_turn_longest_take_it_as_one_lot() {
    let (mut h, added, todos) = due(4, 3);
    let [a, b, c, d] = [added[0].1, added[1].1, added[2].1, added[3].1];
    assert_eq!(begun(&todos), [(a, "check"), (b, "check"), (c, "check")]);
    for work in [a, b, c] {
        assert_eq!(lists(&h, work), [listed(&[a, b, c])], "{work}");
        assert_eq!(h.d().held(work), None);
    }
    assert_eq!(lists(&h, d), Vec::<String>::new());
    assert_eq!(kept_from(&h, d), Some(a));
    let at_once = h.d().at_once();
    assert_eq!(at_once.lot_of(Some(PROJECT)), Some(&[a, b, c][..]));
    assert_eq!(
        h.d().lot_of(d, &at_once),
        [a, b, c],
        "the lot the page names to the fourth"
    );
    // Two of the lot have landed; the third has not, and still holds the turn, so the fourth still waits.
    for work in [a, b] {
        assert_eq!(begun(&checked(&mut h, work, "yes", None)), [(work, "land")]);
        assert_eq!(begun(&h.hands_in(work, &[("merged", None)])), []);
    }
    assert_eq!(kept_from(&h, d), Some(c));
    assert_eq!(lists(&h, c), [listed(&[a, b, c])]);
    assert_eq!(
        h.d().lot_of(d, &h.d().at_once()),
        [c],
        "the works of the lot that have not ended"
    );
}

// With three works let be in a lot and four due to check at once, each work of the lot is in the lot that has the turn,
// which is its own list; the fourth, which waits outside it and has no list, is in none, though the page names the lot it
// waits for to it. Fails where the fourth is given the lot it waits for as its own, or a work of the lot is given none.
#[test]
fn a_work_is_in_the_lot_its_own_list_names_only_where_that_lot_has_the_turn() {
    let (h, added, _) = due(4, 3);
    let [a, b, c, d] = [added[0].1, added[1].1, added[2].1, added[3].1];
    for work in [a, b, c] {
        assert_eq!(
            h.d().own_lot(work, &h.d().at_once()).map(|lot| lot.works),
            Some(vec![a, b, c]),
            "{work}"
        );
    }
    assert_eq!(
        h.d().own_lot(d, &h.d().at_once()),
        None,
        "the fourth waits outside the lot that has the turn"
    );
    assert_eq!(
        h.d().lot_of(d, &h.d().at_once()),
        [a, b, c],
        "the page names the lot it waits for to it"
    );
}

// A work whose check left its lot is in no lot, though the list it holds still names it: the lot that has the turn is
// made anew without it, and the works that stay are in that. Fails where the work that left is given the list it holds as
// the lot it is in, which no longer has the turn.
#[test]
fn a_work_whose_check_left_its_lot_is_in_no_lot_and_the_works_that_stay_are_in_the_lot_made_anew() {
    let (mut h, added, _) = due(3, 3);
    let [a, b, c] = [added[0].1, added[1].1, added[2].1];
    checked(&mut h, b, "held", Some(LOT));
    let in_lot = |h: &H, work| h.d().own_lot(work, &h.d().at_once()).map(|lot| lot.works);
    assert_eq!(in_lot(&h, b), None, "{:?}", lists(&h, b));
    assert_eq!(in_lot(&h, a), Some(vec![a, c]));
    assert_eq!(in_lot(&h, c), Some(vec![a, c]));
}

// A work that comes to want the turn while a lot of two holds it, as its own pause is lifted, begins nothing though the
// lot has room for a third, until the lot has merged; it is then listed alone. Fails where the newcomer is put into the
// lot, which would begin the lot's checks again, or begins while the lot holds the turn.
#[test]
fn a_work_that_comes_to_want_the_turn_while_a_lot_holds_it_waits_though_the_lot_has_room() {
    let mut h = H::with_slots(vec![lots_flow()], 8);
    declare(&mut h, 3);
    let (_, a) = h.add_let_on(new_item("a", &[], "lots"));
    let (_, b) = h.add_let_on(new_item("b", &[], "lots"));
    let (_, e) = h.add_let_on(new_item("e", &[], "lots"));
    pauses(&mut h, e);
    assert_eq!(begun(&h.outside("main", "Main is at 1.")), [(a, "check"), (b, "check")]);
    assert_eq!(begun(&h.on(e, Event::Resumed)), []);
    assert_eq!(kept_from(&h, e), Some(a));
    assert_eq!(lists(&h, e), Vec::<String>::new());
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    assert_eq!(begun(&h.hands_in(a, &[("merged", None)])), []);
    assert_eq!(kept_from(&h, e), Some(b));
    assert_eq!(begun(&checked(&mut h, b, "yes", None)), [(b, "land")]);
    assert_eq!(begun(&h.hands_in(b, &[("merged", None)])), [(e, "check")]);
    assert_eq!(lists(&h, e), [listed(&[e])]);
}

// A work of a lot that leaves it without landing, here as its own pause holds it once its check ended, has the lot made
// anew: the works that stay, in their order, then the work that has waited longest, the list written once into each.
// The new list stops the checks under way of the works that stay, the engine's acts, which begin again on it once
// stopped; the work that left is told no new list. Fails where the work that left stays listed, a work is written the
// list twice or not at all, or a check under way for the old list goes on.
#[test]
fn a_lot_a_work_leaves_is_made_anew_and_stops_the_checks_under_way_which_begin_again() {
    let (mut h, added, _) = due(5, 3);
    let [a, b, c, d, e] = [added[0].1, added[1].1, added[2].1, added[3].1, added[4].1];
    pauses(&mut h, b);
    let todos = checked(&mut h, b, "yes", None);
    let anew = listed(&[a, c, d]);
    assert_eq!(stopped(&todos), [a, c]);
    assert_eq!(begun(&todos), [(d, "check")]);
    assert_eq!(lists(&h, a), [listed(&[a, b, c]), anew.clone()]);
    assert_eq!(lists(&h, c), [listed(&[a, b, c]), anew.clone()]);
    assert_eq!(lists(&h, d), [anew]);
    assert_eq!(lists(&h, b), [listed(&[a, b, c])]);
    assert_eq!(kept_from(&h, e), Some(a));
    assert_eq!(begun(&h.stops(a)), [(a, "check")]);
    assert_eq!(begun(&h.stops(c)), [(c, "check")]);
    assert_eq!(lists(&h, a).len(), 2, "the list is written once");
    let (run, cell, ..) = h.round(a);
    assert_eq!(cell, "check");
    let runs: BTreeSet<RunId> = (h.d().work(a).unwrap().work.records.started.iter())
        .map(|s| s.run)
        .collect();
    assert_eq!(runs.len(), 2, "the check runs again, in a run of its own: {run:?}");
}

// A work of a lot whose check passes while its own pause holds it leaves the lot before the lot lands: the merge under
// way of the work whose check passed before it is stopped, and that work and the third are checked again without the
// work paused, on a list of their own. Fails where a merge of the lot goes on once a work of it is paused, or where the
// works that stay are not checked again.
#[test]
fn a_work_paused_as_its_check_passed_stops_the_lots_merge_and_the_others_are_checked_again_without_it() {
    let (mut h, added, _) = due(3, 3);
    let [a, b, c] = [added[0].1, added[1].1, added[2].1];
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    pauses(&mut h, b);
    let todos = checked(&mut h, b, "yes", None);
    assert_eq!(stopped(&todos), [a, c], "the merge under way and the check under way");
    assert_eq!(begun(&todos), []);
    let anew = listed(&[a, c]);
    assert_eq!(lists(&h, a), [listed(&[a, b, c]), anew.clone()]);
    assert_eq!(lists(&h, c), [listed(&[a, b, c]), anew]);
    assert_eq!(lists(&h, b), [listed(&[a, b, c])]);
    assert_eq!(begun(&h.stops(a)), [(a, "check")], "checked again without it");
    assert_eq!(begun(&h.stops(c)), [(c, "check")]);
}

// A driver opened again on the store while a lot holds the turn gives the same lot, though it has not been told yet how
// many works the project lets be in one: the rounds under way of the lot are given again, the list is written into no
// work again, and the work that waits still waits for the lot. Fails where the lot is made anew of one work as the
// driver opens, or a list is written again.
#[test]
fn a_driver_opened_again_gives_the_same_lot_and_writes_no_list() {
    let (mut h, added, _) = due(4, 3);
    let [a, b, c, d] = [added[0].1, added[1].1, added[2].1, added[3].1];
    let todos = h.restart();
    assert!(
        (todos.iter()).all(|todo| [a, b, c].contains(&todo.work)),
        "only the lot's rounds are given: {todos:?}"
    );
    assert_eq!(h.d().at_once().lot_of(Some(PROJECT)), Some(&[a, b, c][..]));
    for work in [a, b, c] {
        assert_eq!(lists(&h, work), [listed(&[a, b, c])], "{work}");
    }
    assert_eq!(kept_from(&h, d), Some(a));
}

// A work whose check left its lot, as it does not merge onto the works before it, waits for a list of its own and wants
// the turn: it is given no list while a work of the list it left holds the turn, and once the work before it lets the
// turn go, it is listed alone and its check runs again; main moving meanwhile gives it no list. Fails where it is listed
// with the works it did not merge onto, as main moving would have it hold the turn, waits for main, or is never listed
// again.
#[test]
fn a_work_that_left_its_lot_is_listed_again_once_no_work_of_that_lot_holds_the_turn() {
    let (mut h, added, _) = due(2, 2);
    let (a, b) = (added[0].1, added[1].1);
    let todos = checked(&mut h, b, "held", Some(LOT));
    assert_eq!(stopped(&todos), [a], "the list of the work left stops its check");
    assert_eq!(lists(&h, a), [listed(&[a, b]), listed(&[a])]);
    assert_eq!(lists(&h, b), [listed(&[a, b])]);
    // The walk waits at the cell after the check, whose precondition what the check wrote does not meet, for the
    // source of the list.
    let waits_for_a_list = |h: &H| {
        let decision = h.decision(b);
        matches!(&decision, Decision::Wait { on, .. }
            if matches!(&on[..], [Waited::Outside { source, .. }] if source.as_str() == LOT))
    };
    assert!(waits_for_a_list(&h), "{:?}", h.decision(b));
    assert_eq!(begun(&h.stops(a)), [(a, "check")]);
    assert!(waits_for_a_list(&h), "{:?}", h.decision(b));
    // Main moves while the lot it left holds the turn: main is new to the work's check, yet the work holds no turn, is
    // given no list and begins nothing, and the lot goes on as it is.
    let todos = h.outside("main", "Main is at 2.");
    assert_eq!(begun(&todos), Vec::<(WorkNumber, &str)>::new());
    assert_eq!(stopped(&todos), Vec::<WorkNumber>::new());
    assert_eq!(lists(&h, a), [listed(&[a, b]), listed(&[a])]);
    assert_eq!(lists(&h, b), [listed(&[a, b])]);
    // The work before it is paused and lets the turn go as its check ends.
    pauses(&mut h, a);
    let todos = checked(&mut h, a, "yes", None);
    assert_eq!(begun(&todos), [(b, "check")]);
    assert_eq!(lists(&h, b), [listed(&[a, b]), listed(&[b])]);
    assert_eq!(h.d().held(b), None);
}

// A work whose check left its lot still waits for a list of its own where main moved while that lot holds the turn:
// when another work then leaves the lot, the lot is made anew without the work that left it. Fails where main moving
// makes it an ordinary waiting work, which the lot made anew takes back among the works it does not merge onto.
#[test]
fn a_work_that_left_its_lot_is_not_put_back_into_it_where_main_moved_and_the_lot_is_made_anew() {
    let (mut h, added, _) = due(3, 2);
    let [a, b, c] = [added[0].1, added[1].1, added[2].1];
    checked(&mut h, b, "held", Some(LOT));
    assert_eq!(lists(&h, a), [listed(&[a, b]), listed(&[a, c])]);
    h.stops(a);
    h.outside("main", "Main is at 2.");
    // The third work leaves the lot as its own pause holds it once its check ended.
    pauses(&mut h, c);
    checked(&mut h, c, "yes", None);
    assert_eq!(lists(&h, a).last(), Some(&listed(&[a])));
    assert_eq!(
        lists(&h, b),
        [listed(&[a, b])],
        "not listed with the work it does not merge onto"
    );
}

// A work whose check left its lot and that is then sent back to an earlier cell lets the turn go; once it comes to the
// check again, with no list written since, it still waits for a list of its own: a lot made anew while a work of the
// list it left holds the turn does not take it, and it is listed once none does. Fails where coming back to the check
// makes it an ordinary waiting work, which the lot made anew takes back among the works it does not merge onto.
#[test]
fn a_work_that_left_its_lot_and_was_sent_back_still_waits_for_a_list_of_its_own_as_it_comes_back_to_the_check() {
    let mut h = H::with_slots(vec![mending_flow()], 8);
    declare(&mut h, 2);
    let added: Vec<WorkNumber> = (0..3)
        .map(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "lots")).1)
        .collect();
    h.outside("main", "Main is at 1.");
    let [a, b, c] = [added[0], added[1], added[2]];
    checked(&mut h, b, "held", Some(LOT));
    assert_eq!(lists(&h, a), [listed(&[a, b]), listed(&[a, c])]);
    h.stops(a);
    // The owner sends the work back: its agent mends it, and its walk comes back to the check.
    let note = support::wrote("note", decide::Outsider::Person, None);
    assert_eq!(begun(&h.on(b, note)), [(b, "mend")]);
    assert_eq!(begun(&h.hands_in(b, &[("mended", None)])), []);
    // The third work leaves the lot, its own pause holding it as its check ends: the lot is made anew without the work
    // that left it.
    pauses(&mut h, c);
    checked(&mut h, c, "yes", None);
    assert_eq!(lists(&h, a).last(), Some(&listed(&[a])));
    assert_eq!(
        lists(&h, b),
        [listed(&[a, b])],
        "not listed with the work it does not merge onto"
    );
    // The work before it lets the turn go as its check ends, its own pause holding it: the work is listed alone.
    h.stops(a);
    pauses(&mut h, a);
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(b, "check")]);
    assert_eq!(lists(&h, b), [listed(&[a, b]), listed(&[b])]);
}

// A cancel of a work whose merge round is under way, as it waits for the other works of its lot, is refused as for any
// merge under way; once a new list has stopped that round, the same cancel is taken. Fails where the cancel is taken
// while the merge may still land, or is refused after the round was stopped.
#[test]
fn a_cancel_is_refused_while_the_merge_waits_for_the_lot_and_taken_once_a_new_list_stopped_it() {
    let (mut h, added, _) = due(2, 2);
    let ((ia, a), b) = (added[0], added[1].1);
    pauses(&mut h, b);
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    let refused = NotMade {
        at: 0,
        item: ia,
        why: Refused::Unchangeable(Unchangeable::MergeUnderWay),
    };
    let not_changed = Failed::NotChanged {
        asked: 1,
        refused: vec![refused],
    };
    assert_eq!(cancel_refused(&mut h, ia), not_changed);
    // The other work leaves the lot: the new list stops the merge under way.
    let todos = checked(&mut h, b, "yes", None);
    assert_eq!(stopped(&todos), [a]);
    assert_eq!(lists(&h, a), [listed(&[a, b]), listed(&[a])]);
    h.stops(a);
    let (changed, _) = h.changes(vec![(ia, Asked::Cancel)]).expect("the cancel is taken");
    assert_eq!(changed, [true]);
}

// The engine stops and starts again between the hand-ins of a lot of two: the second work's check passed and its merge
// is under way, the first's check is under way, and, where `main_moves`, main moved meanwhile. Opened again, the driver
// writes the list anew, the same works in the same order, into each work, which stops both rounds instead of giving them
// again: the first's check would wait for the verdict the second's check asked for, which no round under way gives
// again, and the second's merge for the first's. Once both are stopped, both are checked again on the original list,
// their rounds under way together, as works in the queue to check and merge finish there though nothing is open.
fn opened_again_between_the_hand_ins(main_moves: bool) {
    let (mut h, added, _) = due(2, 2);
    let (a, b) = (added[0].1, added[1].1);
    assert_eq!(begun(&checked(&mut h, b, "yes", None)), [(b, "land")]);
    if main_moves {
        let todos = h.outside("main", "Main is at 2.");
        assert_eq!(begun(&todos), Vec::<(WorkNumber, &str)>::new());
        assert_eq!(stopped(&todos), Vec::<WorkNumber>::new());
    }
    let todos = h.reopen();
    assert_eq!(
        begun(&todos),
        Vec::<(WorkNumber, &str)>::new(),
        "given again: {todos:?}"
    );
    assert_eq!(stopped(&todos), [a, b]);
    let twice = [listed(&[a, b]), listed(&[a, b])];
    for work in [a, b] {
        assert_eq!(lists(&h, work), twice, "{work}");
    }
    // The project declaration is read again on restart. The rounds stopped, the works stand in the project's queue to
    // check and merge, which they finish though the driver closed the scope as it opened (the owner's answer to the
    // plan's question `stop-in-merge-queue`): each is checked again on the same list as its round stops.
    declare(&mut h, 2);
    assert_eq!(begun(&h.stops(a)), [(a, "check")]);
    assert_eq!(begun(&h.stops(b)), [(b, "check")]);
    for work in [a, b] {
        assert_eq!(lists(&h, work), twice, "written once: {work}");
    }
}

#[test]
fn a_driver_opened_again_between_the_hand_ins_of_a_lot_writes_the_list_anew_and_checks_every_work_of_it_again() {
    opened_again_between_the_hand_ins(false);
}

#[test]
fn a_driver_opened_again_between_the_hand_ins_of_a_lot_where_main_moved_writes_the_list_anew_and_checks_every_work_again()
 {
    opened_again_between_the_hand_ins(true);
}

// A lot of two whose second work's check passed and whose merge is under way: the first work's check fails in passing
// after the verdict, and is tried again once its wait ends. Before it is given its round, the driver writes the list
// anew into each work, which stops the second's merge; the first's check goes on in the same run, and the second's
// begins again once its merge is stopped. Reference: the work's plan 4(e), second part, and acceptance 36. Fails where
// the first's check is tried again alone, its round waiting for a verdict that only the second's check gives, while the
// second's merge waits for the first's.
#[test]
fn a_check_tried_again_after_the_others_of_its_lot_handed_in_has_the_list_written_anew_and_every_work_checked_again() {
    let (mut h, added, _) = due(2, 2);
    let (a, b) = (added[0].1, added[1].1);
    let wait = fails(&mut h, a);
    assert_eq!(begun(&checked(&mut h, b, "yes", None)), [(b, "land")]);
    let runs = check_runs(&h, a);
    let todos = h.answer(a, wait);
    assert_eq!(stopped(&todos), [b], "the merge under way is stopped");
    assert_eq!(begun(&todos), [(a, "check")]);
    assert_eq!(check_runs(&h, a), runs, "the check goes on in the run it failed in");
    for work in [a, b] {
        assert_eq!(lists(&h, work), [listed(&[a, b]), listed(&[a, b])], "{work}");
    }
    assert_eq!(begun(&h.stops(b)), [(b, "check")]);
}

// A lot of two whose works' checks have both passed, each work's merge under way: the first's merge fails in passing,
// which keeps the turn while it waits to be tried again, and a datum the engine writes into the first alone, which its
// check watches, runs its check again. Before that check is given its round, the driver writes the list anew into each
// work, which stops the other's merge, and both are checked again. Reference: the work's plan 4(e), second part, and
// acceptance 36. Fails where the first is checked again alone while the other waits to merge on the verdict before.
#[test]
fn a_datum_written_into_one_work_of_a_lot_past_its_check_has_the_list_written_anew_and_every_work_checked_again() {
    let (mut h, added, _) = due_in(lots_flow_watching(true), 2, 2);
    let (a, b) = (added[0].1, added[1].1);
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    assert_eq!(begun(&checked(&mut h, b, "yes", None)), [(b, "land")]);
    fails(&mut h, a);
    let todos = h.on(a, support::wrote(NOTICE, Outsider::Outside, None));
    assert_eq!(stopped(&todos), [b], "the other's merge is stopped");
    assert_eq!(begun(&todos), [(a, "check")]);
    for work in [a, b] {
        assert_eq!(lists(&h, work), [listed(&[a, b]), listed(&[a, b])], "{work}");
    }
    assert_eq!(begun(&h.stops(b)), [(b, "check")]);
}

// As above, the datum written into the second work, whose merge failed in passing, while the first's round of the check
// is still under way, as it is between the verdict and its hand-in: the second's check runs again on the list it was
// checked on, a check of its own that the first's round, which took the verdict before, is no part of. The list is
// written anew, which stops the first's round, and the second's check begins only once that round has ended, with the
// first's, so that no round of the new check shares what the rounds of the check before came to. Fails where the
// second's check begins while the first's round of the check before is under way.
#[test]
fn a_check_run_again_on_its_list_while_another_round_of_its_lot_is_under_way_has_the_list_written_anew() {
    let (mut h, added, _) = due_in(lots_flow_watching(true), 2, 2);
    let (a, b) = (added[0].1, added[1].1);
    assert_eq!(begun(&checked(&mut h, b, "yes", None)), [(b, "land")]);
    fails(&mut h, b);
    let todos = h.on(b, support::wrote(NOTICE, Outsider::Outside, None));
    assert_eq!(stopped(&todos), [a], "the round of the check before is stopped");
    assert_eq!(begun(&todos), Vec::<(WorkNumber, &str)>::new());
    for work in [a, b] {
        assert_eq!(lists(&h, work), [listed(&[a, b]), listed(&[a, b])], "{work}");
    }
    assert_eq!(kept_from(&h, b), Some(a));
    let at_once = h.d().at_once();
    assert_eq!(at_once.lot_of(Some(PROJECT)), Some(&[a, b][..]));
    assert_eq!(
        h.d().lot_of(b, &at_once),
        [a],
        "only the other work holds back this check"
    );
    assert_eq!(begun_sorted(&h.stops(a)), [(a, "check"), (b, "check")]);
}

// Main moves after a lot of two was checked, while one work's merge is under way and the other's check, whose round read
// main before it moved, is under way still: once that round hands in, main is new to its check, which is to run again.
// Before it is given its round, the driver writes the list anew, which stops the merge under way, and both works are
// checked again on main's new head. Reference: the work's plan 4(e), second part; this takes the place of the acts' test
// of a lot's merge that waits while a check of its lot runs again, which the driver no longer gives. Fails where the
// check runs again alone while the other's merge waits for its merge.
fn main_moves_between_the_check_and_the_merge(merging: usize) {
    let (mut h, added, _) = due(2, 2);
    let works = [added[0].1, added[1].1];
    let (merges, checks) = (works[merging], works[1 - merging]);
    assert_eq!(begun(&checked(&mut h, merges, "yes", None)), [(merges, "land")]);
    assert_eq!(
        begun(&h.outside("main", "Main is at 2.")),
        Vec::<(WorkNumber, &str)>::new()
    );
    let todos = checked(&mut h, checks, "yes", None);
    assert_eq!(stopped(&todos), [merges], "the merge under way is stopped");
    assert_eq!(begun(&todos), [(checks, "check")]);
    for work in works {
        assert_eq!(lists(&h, work), [listed(&works), listed(&works)], "{work}");
    }
    assert_eq!(begun(&h.stops(merges)), [(merges, "check")]);
}

#[test]
fn where_main_moves_while_the_first_work_of_a_lot_merges_and_the_second_checks_both_are_checked_again() {
    main_moves_between_the_check_and_the_merge(0);
}

#[test]
fn where_main_moves_while_the_last_work_of_a_lot_merges_and_the_first_checks_both_are_checked_again() {
    main_moves_between_the_check_and_the_merge(1);
}

// A work of a lot of two whose check fails in passing after the lot's verdict, each time it is tried, while the other
// work's check passes again each time and its merge begins: each try has the list written anew, and the count of the
// failures in a row goes on through it, the check going on in the same run, so that the work is paused at its ninth
// failure, as a round that fails in passing is tried eight times. Reference: the work's acceptance 37, and the engine's
// rule of failures in passing (`decide::run`). Fails where a list written anew begins the count again, which tries the
// check for good.
#[test]
fn a_check_failing_in_passing_after_its_lots_verdict_pauses_its_work_at_the_ninth_failure_though_its_list_is_written_anew()
 {
    let (mut h, added, _) = due(2, 2);
    let (a, b) = (added[0].1, added[1].1);
    let runs = check_runs(&h, a);
    for tried in 1..=8 {
        let wait = fails(&mut h, a);
        assert_eq!(begun(&checked(&mut h, b, "yes", None)), [(b, "land")], "try {tried}");
        let todos = h.answer(a, wait);
        assert_eq!(stopped(&todos), [b], "try {tried}");
        assert_eq!(begun(&todos), [(a, "check")], "try {tried}");
        assert_eq!(lists(&h, a).len(), tried + 1, "try {tried}");
        assert_eq!(begun(&h.stops(b)), [(b, "check")], "try {tried}");
    }
    assert_eq!(check_runs(&h, a), runs, "one run of the check");
    let reason = "HTTP 404: Not Found (GET repos/o/r/actions/runs/12/jobs)";
    let (run, ..) = h.round(a);
    let spent = h.spent();
    let todos = h.on(
        a,
        Event::Failed {
            run,
            why: reason.to_string(),
            failure: decide::run::Failure::Passing,
            resets: None,
            hindrance: None,
            spent,
            stopped_after_ms: None,
        },
    );
    assert_eq!(begun(&todos), Vec::<(WorkNumber, &str)>::new());
    let records = &h.d().work(a).unwrap().work.records;
    assert!(decide::paused(records), "paused at the ninth failure");
    assert!(
        records
            .pauses
            .last()
            .and_then(|pause| pause.why.as_deref())
            .is_some_and(|why| why.contains(reason))
    );
}

/// Whether the work's walk waits for main alone.
fn waits_for_main(h: &H, work: WorkNumber) -> bool {
    matches!(&h.decision(work), Decision::Wait { on, .. }
        if matches!(&on[..], [Waited::Outside { source, .. }] if source.as_str() == "main"))
}

// A lot of two whose one verdict is held, as what failed fails on main as well, and a third work that waits for the turn:
// both rounds took that verdict, and the works hand in one after the other, the one that hands in first waiting for main
// and letting the turn go. The other's round, which took the same verdict, is not stopped and is written no new list: it
// hands in held too, and both wait for main. The lot is then over, and the third work is given the turn alone; it is held
// too. Once main moves the two are checked again together, the list they were held on written anew into each before
// either round is given, so that the check runs once on each version of the list, and no round is stopped. `first` is
// the place in the lot of the work that hands in first. Reference: the work's acceptance 11 (where what fails also fails
// on main, every work of the lot is held and waits for main), 46 and 48, plan 4(b), 4(e) and 6 (`check`, held: every
// work held, `waits_for` main), and decision a-red-the-change-did-not-make-is-not-sent-back (one red on main holds the
// lot). Fails where the first hand-in makes the lot anew, which stops the other's round and checks it again in new runs
// of the host while main is still red; where the third work is not given the turn once both have handed in; or where
// a check begins on the version of the list its run ended on.
fn a_held_lot_hands_in(first: usize) {
    let (mut h, added, _) = due(3, 2);
    let works = [added[0].1, added[1].1];
    let (one, other, third) = (works[first], works[1 - first], added[2].1);
    let todos = checked(&mut h, one, "held", Some("main"));
    assert!(waits_for_main(&h, one), "{:?}", h.decision(one));
    assert_eq!(
        stopped(&todos),
        Vec::<WorkNumber>::new(),
        "the other's round, which took the held verdict, goes on"
    );
    assert_eq!(begun(&todos), Vec::<(WorkNumber, &str)>::new());
    assert_eq!(lists(&h, other), [listed(&works)], "no new list");
    assert_eq!(kept_from(&h, third), Some(works[0]), "the third waits for the lot");
    let todos = checked(&mut h, other, "held", Some("main"));
    assert_eq!(begun(&todos), [(third, "check")], "the lot is over");
    assert!(waits_for_main(&h, other), "{:?}", h.decision(other));
    assert_eq!(lists(&h, third), [listed(&[third])]);
    assert_eq!(
        begun(&checked(&mut h, third, "held", Some("main"))),
        Vec::<(WorkNumber, &str)>::new()
    );
    let todos = h.outside("main", "Main is at 2.");
    assert_eq!(begun_sorted(&todos), [(works[0], "check"), (works[1], "check")]);
    assert_eq!(stopped(&todos), Vec::<WorkNumber>::new());
    for work in works {
        assert_eq!(lists(&h, work), [listed(&works), listed(&works)], "{work}");
    }
}

#[test]
fn a_lot_held_as_what_failed_fails_on_main_too_where_its_first_work_hands_in_first_has_every_work_wait_for_main() {
    a_held_lot_hands_in(0);
}

#[test]
fn a_lot_held_as_what_failed_fails_on_main_too_where_its_last_work_hands_in_first_has_every_work_wait_for_main() {
    a_held_lot_hands_in(1);
}

// A lot of two whose verdict held it: the first work's round of the check fails in passing after the verdict, and the
// second hands in held, waiting for main and staying of its lot. The first's check is tried again once its wait ends:
// the second, held with its lot, is past its check, so the driver writes the list anew into each work before it gives
// the round, and both checks begin together, the first going on in the run it failed in. Reference: the work's
// acceptance 49 and plan 4(e) (a work held with its lot counts as past its check). Fails where the first's check is
// tried again alone, its round waiting for a verdict that only a round of the second's check would give.
#[test]
fn a_check_tried_again_after_the_other_of_its_held_lot_handed_in_has_the_list_written_anew_and_both_checked_again() {
    let (mut h, added, _) = due(2, 2);
    let (a, b) = (added[0].1, added[1].1);
    let wait = fails(&mut h, a);
    assert_eq!(
        begun(&checked(&mut h, b, "held", Some("main"))),
        Vec::<(WorkNumber, &str)>::new()
    );
    assert!(waits_for_main(&h, b), "{:?}", h.decision(b));
    let runs = check_runs(&h, a);
    let todos = h.answer(a, wait);
    assert_eq!(stopped(&todos), Vec::<WorkNumber>::new());
    assert_eq!(begun_sorted(&todos), [(a, "check"), (b, "check")]);
    assert_eq!(check_runs(&h, a), runs, "the check goes on in the run it failed in");
    for work in [a, b] {
        assert_eq!(lists(&h, work), [listed(&[a, b]), listed(&[a, b])], "{work}");
    }
}

/// A lot of two whose checks both failed in passing and are to be tried again, each work paused by the engine as it
/// waited: each wait ended while its pause held the work. Gives the driver, the items and the works.
fn held_by_the_engines_pauses() -> (H, [(ItemNumber, WorkNumber); 2]) {
    let (mut h, added, _) = due(2, 2);
    let (a, b) = (added[0].1, added[1].1);
    let wait_a = fails(&mut h, a);
    let wait_b = fails(&mut h, b);
    pauses(&mut h, a);
    pauses(&mut h, b);
    assert_eq!(begun(&h.answer(a, wait_a)), Vec::<(WorkNumber, &str)>::new());
    assert_eq!(begun(&h.answer(b, wait_b)), Vec::<(WorkNumber, &str)>::new());
    (h, [added[0], added[1]])
}

#[test]
fn letting_on_one_member_of_a_paused_lot_checks_it_without_its_paused_peer() {
    let (mut h, [(_, a), (_, b)]) = held_by_the_engines_pauses();
    assert_eq!(begun(&h.let_on(a)), [(a, "check")]);
    assert_eq!(lists(&h, a), [listed(&[a, b]), listed(&[a])]);
    assert_eq!(h.d().held(b), Some(Holder::Pause));
    assert_eq!(begun(&h.let_on(b)), []);
    assert_eq!(kept_from(&h, b), Some(a));
}

#[test]
fn letting_on_a_paused_single_work_check_retries_its_original_run() {
    let (mut h, added, _) = due(1, 1);
    let work = added[0].1;
    let original = check_runs(&h, work);
    let wait = fails(&mut h, work);
    assert!(begun(&pauses(&mut h, work)).is_empty());
    assert!(begun(&h.answer(work, wait)).is_empty());
    assert_eq!(begun(&h.let_on(work)), [(work, "check")]);
    assert_eq!(check_runs(&h, work), original);
}

#[test]
fn a_work_waiting_after_a_failed_check_can_still_be_cancelled_while_its_peer_checks() {
    let (mut h, [(_, a), (ib, b)]) = held_by_the_engines_pauses();
    assert_eq!(begun(&h.let_on(a)), [(a, "check")]);
    let todos = h.changes(vec![(ib, Asked::Cancel)]).expect("the cancel is taken").1;
    assert_eq!(begun(&todos), []);
    assert_eq!(stopped(&todos), []);
    assert_eq!(lists(&h, a), [listed(&[a, b]), listed(&[a])]);
}

fn drain_two_lots(stop: bool) {
    let (mut h, added, _) = due(3, 2);
    let [a, b, c] = [added[0].1, added[1].1, added[2].1];
    assert_eq!(h.d().items_in_flight(), 3, "the next lot will still run after Stop");
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    if stop {
        let now = h.now();
        h.dm().ask_to_stop(now, false, OnRestart::Held).expect("stop kept");
    } else {
        h.close_all();
    }
    assert_eq!(begun(&checked(&mut h, b, "yes", None)), [(b, "land")]);
    assert_eq!(h.d().items_in_flight(), 3);
    let done = h.hands_in(a, &[("merged", None)]);
    assert_eq!(begun(&h.released(done)), []);
    assert_eq!(h.d().items_in_flight(), 2);
    let done = h.hands_in(b, &[("merged", None)]);
    assert_eq!(begun(&h.released(done)), [(c, "check")]);
    assert_eq!(h.d().items_in_flight(), 1);
    assert!(!h.d().may_end());
    assert_eq!(begun(&checked(&mut h, c, "yes", None)), [(c, "land")]);
    assert!(!h.d().may_end());
    let done = h.hands_in(c, &[("merged", None)]);
    assert_eq!(
        h.d().items_in_flight(),
        1,
        "the last work still has to release its checkout"
    );
    assert_eq!(begun(&h.released(done)), []);
    assert_eq!(h.d().may_end(), stop);
    assert_eq!(h.d().items_in_flight(), 0);
    assert_eq!(h.d().works_going_on(), 0);
    for work in [a, b, c] {
        assert_eq!(check_runs(&h, work).len(), 1);
    }
}

#[test]
fn closing_every_item_drains_the_current_lot_and_the_works_in_line() {
    drain_two_lots(false);
}

#[test]
fn a_normal_stop_drains_the_current_lot_and_the_works_in_line() {
    drain_two_lots(true);
}

#[test]
fn a_check_that_needs_another_main_pauses_and_the_queue_goes_on() {
    let (mut h, added, _) = due(2, 1);
    let (a, b) = (added[0].1, added[1].1);
    h.close_all();
    assert_eq!(begun(&checked(&mut h, a, "held", Some("main"))), [(b, "check")]);
    assert!(waits_for_main(&h, a));
    assert_eq!(begun(&checked(&mut h, b, "yes", None)), [(b, "land")]);
}

// Every item closed while the work that holds the turn waits to try its check again, the works stand in the project's
// queue to check and merge, which they finish though nothing is open (the owner's answer to the plan's question
// `stop-in-merge-queue`): the holder keeps the turn and tries its check again as its wait ends, the next work waiting
// for it. Fails where the closing takes the turn from it, as a stop of the engine does.
#[test]
fn the_holder_waiting_for_a_retry_as_every_item_closes_keeps_the_turn_and_tries_its_check_again() {
    let (mut h, added, _) = due(3, 1);
    let [a, b, c] = [added[0].1, added[1].1, added[2].1];
    let wait = fails(&mut h, a);
    pauses(&mut h, b);
    assert_eq!(begun(&h.close_all()), []);
    assert_eq!(kept_from(&h, c), Some(a));
    assert_eq!(h.d().held(b), Some(Holder::Pause));
    assert_eq!(begun(&h.answer(a, wait)), [(a, "check")]);
}

#[test]
fn the_next_lot_can_begin_immediately_if_the_holder_is_waiting_for_a_retry_at_a_normal_stop() {
    let (mut h, added, _) = due(3, 1);
    let [a, b, c] = [added[0].1, added[1].1, added[2].1];
    fails(&mut h, a);
    pauses(&mut h, b);
    let now = h.now();
    let todos = h.dm().ask_to_stop(now, false, OnRestart::Held).expect("stop kept");
    assert_eq!(begun(&todos), [(c, "check")]);
    assert_eq!(h.d().held(b), Some(Holder::Pause));
    assert!(!h.d().may_end());
}

#[test]
fn a_normal_stop_never_takes_a_later_arrival_into_the_next_lot() {
    let (mut h, added, _) = due(3, 1);
    let [a, b, c] = [added[0].1, added[1].1, added[2].1];
    pauses(&mut h, b);
    let now = h.now();
    let todos = h.dm().ask_to_stop(now, false, OnRestart::Held).expect("stop kept");
    assert_eq!(begun(&todos), []);
    assert_eq!(begun(&h.let_on(b)), []);
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    assert_eq!(begun(&h.hands_in(a, &[("merged", None)])), [(c, "check")]);
    assert_eq!(begun(&checked(&mut h, c, "yes", None)), [(c, "land")]);
    assert_eq!(begun(&h.hands_in(c, &[("merged", None)])), []);
    assert!(h.d().may_end());
    assert_eq!(lists(&h, b), Vec::<String>::new());
}

// A lot of two whose verdict held both works, checked again on the list they were held on once main moved, with no new
// list written: the second's check passes and its merge fails in passing while the first's round of that second check is
// still under way, and a datum written into the second alone runs its check again on that list. That is a check of its
// own, which the first's round, begun again on the list as the second's was, is no part of: the list is written anew,
// which stops the first's round, and no round of the new check begins beside it. Reference: the work's plan 4(e), and
// acceptance 44, which holds this of a first check on a list. Fails where the second's check begins while the first's
// round of the check before is under way, and shares in the acts' memory what that check came to.
#[test]
fn a_check_run_again_beside_a_round_begun_again_on_its_list_after_a_held_verdict_has_the_list_written_anew() {
    let (mut h, added, _) = due_in(lots_flow_watching(true), 2, 2);
    let (a, b) = (added[0].1, added[1].1);
    checked(&mut h, a, "held", Some("main"));
    checked(&mut h, b, "held", Some("main"));
    assert_eq!(
        begun_sorted(&h.outside("main", "Main is at 2.")),
        [(a, "check"), (b, "check")]
    );
    assert_eq!(begun(&checked(&mut h, b, "yes", None)), [(b, "land")]);
    fails(&mut h, b);
    let todos = h.on(b, support::wrote(NOTICE, Outsider::Outside, None));
    assert_eq!(stopped(&todos), [a], "the round of the check before is stopped");
    assert_eq!(begun(&todos), Vec::<(WorkNumber, &str)>::new());
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(begun_sorted(&h.stops(a)), [(a, "check"), (b, "check")]);
}

// Main moves while both checks of a lot of two are under way, and the first hands in while the second's round is under
// way still, as it is between the verdict and its hand-in: main is new to the first's check, which is to run again on
// the list it was checked on. No round of that new check begins beside the second's round of the check before: the list
// is written anew, which stops that round, and both begin once it has ended. Reference: the work's plan 4(e). Fails
// where the first's check begins again as its round hands in, while the second's round of the check before is under way.
#[test]
fn a_check_that_hands_in_where_main_moved_while_another_round_of_its_lot_is_under_way_has_the_list_written_anew() {
    let (mut h, added, _) = due(2, 2);
    let (a, b) = (added[0].1, added[1].1);
    assert_eq!(
        begun(&h.outside("main", "Main is at 2.")),
        Vec::<(WorkNumber, &str)>::new()
    );
    let todos = checked(&mut h, a, "yes", None);
    assert_eq!(stopped(&todos), [b], "the round of the check before is stopped");
    assert_eq!(begun(&todos), Vec::<(WorkNumber, &str)>::new());
    assert_eq!(kept_from(&h, a), Some(b));
    assert_eq!(begun_sorted(&h.stops(b)), [(a, "check"), (b, "check")]);
}

// The engine stops and starts again while the works before a lot's first failing one have merged and that one's check is
// under way, waiting to hand in: the round given again would wait for what the merged work's round came to, which is
// not given again. Opened again, the driver writes into the works still going a list without the merged one, which
// stops the round, and the check runs again on that list. Fails where the lot keeps its list, so that the round waits
// for a work that has ended.
#[test]
fn a_driver_opened_again_after_the_works_before_the_failing_one_merged_lists_the_others_without_them() {
    let (mut h, added, _) = due(2, 2);
    let (a, b) = (added[0].1, added[1].1);
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    h.returns(a, support::hands_in(&[("merged", None)]));
    let todos = h.reopen();
    assert_eq!(stopped(&todos), [b]);
    assert_eq!(lists(&h, b), [listed(&[a, b]), listed(&[b])]);
    declare(&mut h, 2);
    assert_eq!(begun(&h.stops(b)), [(b, "check")]);
}

// The engine stops and starts again while the merge of the work before a lot's first failing one has sent its request
// and that one's check is under way. Opened again, the driver keeps the lot's list while the merge may be on main: no
// round is stopped, and the work waiting outside the lot is given no turn beside it. Once the merge has handed in, the
// other work of the lot is listed alone and its check runs again. Fails where the restart writes the list anew, which
// stops the merge part way, or lists the failing work apart while the merge goes on, so that two lots hold the turn.
#[test]
fn a_driver_opened_again_while_the_works_before_the_failing_one_merge_lets_them_merge_first() {
    let (mut h, added, _) = due(3, 2);
    let (a, b, c) = (added[0].1, added[1].1, added[2].1);
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    h.on(a, sent());
    let todos = h.reopen();
    assert_eq!(stopped(&todos), Vec::<WorkNumber>::new());
    assert_eq!(begun_sorted(&todos), [(a, "land"), (b, "check")]);
    assert_eq!(lists(&h, b), [listed(&[a, b])]);
    declare(&mut h, 2);
    assert_eq!(kept_from(&h, c), Some(a));
    let todos = h.returns(a, support::hands_in(&[("merged", None)]));
    assert_eq!(stopped(&todos), [b]);
    assert_eq!(lists(&h, b), [listed(&[a, b]), listed(&[b])]);
}

/// Puts the item first in the queue, or takes it back; gives what is to be done.
fn put_first(h: &mut H, item: ItemNumber, first: bool) -> Vec<Todo> {
    let (changed, todos) = h.change(item, store::ItemChange::QueueFirst(first));
    assert!(changed, "the mark is made");
    todos
}

// A work put first in the queue while another is checked changes nothing of that check; as the next lot is chosen, it
// takes the turn ahead of the work that has wanted it longer. A work put first and taken back waits its turn again,
// though it has wanted the turn longer than the one that stays first. Fails where the mark stops a check under way or
// writes a list, where the longer wanter is taken before the marked work, or where a mark taken back still counts.
#[test]
fn a_work_put_first_leads_the_next_list_and_stops_no_check_of_the_lot_that_has_the_turn() {
    let (mut h, added, _) = due(3, 1);
    let [a, c] = [added[0].1, added[2].1];
    let todos = put_first(&mut h, added[2].0, true);
    assert_eq!((stopped(&todos), begun(&todos)), (vec![], vec![]));
    put_first(&mut h, added[1].0, true);
    put_first(&mut h, added[1].0, false);
    assert_eq!(lists(&h, a), [listed(&[a])]);
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    assert_eq!(begun(&h.hands_in(a, &[("merged", None)])), [(c, "check")]);
}

// A work put first that its agent is still mending does not want the turn and is listed in no lot, though the turn comes
// free; it takes it only once its walk comes to the check. Fails where the mark lists a work before what comes before
// its check is done.
#[test]
fn a_work_put_first_is_listed_only_once_it_comes_to_its_check() {
    let mut h = H::with_slots(vec![mending_flow()], 8);
    declare(&mut h, 1);
    let added: Vec<(ItemNumber, WorkNumber)> = (0..2)
        .map(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "lots")))
        .collect();
    let [a, b] = [added[0].1, added[1].1];
    let note = support::wrote("note", decide::Outsider::Person, None);
    assert_eq!(begun(&h.on(b, note)), [(b, "mend")]);
    assert_eq!(begun(&h.outside("main", "Main is at 1.")), [(a, "check")]);
    put_first(&mut h, added[1].0, true);
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    assert_eq!(begun(&h.hands_in(a, &[("merged", None)])), []);
    assert_eq!(lists(&h, b), Vec::<String>::new());
    assert_eq!(begun(&h.hands_in(b, &[("mended", None)])), [(b, "check")]);
}

// A work put on hold while it waits for the turn keeps its place in the queue: it takes the turn as the work before it
// lets go. Fails where a hold passes a waiting work over, as the engine's pause does.
#[test]
fn a_work_put_on_hold_while_it_waits_for_the_turn_keeps_its_place() {
    let (mut h, added, _) = due(2, 1);
    let [a, b] = [added[0].1, added[1].1];
    h.change(added[1].0, store::ItemChange::Hold(Some("Not yet.".to_string())));
    assert_eq!(begun(&checked(&mut h, a, "yes", None)), [(a, "land")]);
    assert_eq!(begun(&h.hands_in(a, &[("merged", None)])), [(b, "check")]);
}

/// The line of the cell of [`noticing_flow`] that changes the work.
const EDITS: &str = "main";

/// As [`mending_flow`], where the agent's cell takes agents' and the owner's messages, the lot's block holds the words of the notice
/// (shortened), and a look stands between the check and the merge, as in the engineer's flow.
fn noticing_flow() -> Compiled {
    let flow = r#"
        name = "lots"
        order = ["mend", "check", "look", "land"]
        [limits]
        runs = 3
        returns = 8
        calls = 3
        leaves = 3
    "#;
    let mend = r#"
        title = "Mend"
        kind = "agent"
        line = "main"
        task = "Mend what was asked."
        watches = ["note", "main_agent_messages", "main_owner_messages"]
        reads = ["main_fyi_messages"]
        outputs = ["mended"]

        [kinds]
        note = "last_and_latest"
        main_agent_messages = { new_entries = 3 }
        main_owner_messages = { new_entries = 3 }
        main_fyi_messages = { latest_entries = 3 }
    "#;
    let check = r#"
        title = "Check"
        kind = "engine"
        act = "check"
        takes_turn = true
        watches = ["main", "lot", "mended", "looked"]
        outputs = ["verdict"]
    "#;
    let look = r#"
        title = "Look"
        kind = "engine"
        act = "landable"
        requires = { verdict = "yes" }
        watches = ["verdict"]
        outputs = ["looked"]
    "#;
    let land = r#"
        title = "Land"
        kind = "engine"
        act = "merge"
        takes_turn = true
        requires = { verdict = "yes" }
        watches = ["verdict"]
        outputs = ["merged"]
    "#;
    let lot = "from = \"lot\"\nstops_acts = true\n[writes]\ntext = \"Together: {works}.\"\nbetween = \", \"\n\
               notice_running = \"Running.\"\nnotice_passed = \"Passed.\"\nnotice_request = \"A request blocks it.\"\n";
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/note.toml", "from = \"owner\"\n"),
        ("blocks/mended.toml", ""),
        ("blocks/main.toml", "from = \"main\"\n"),
        ("blocks/lot.toml", lot),
        ("blocks/verdict.toml", "values = [\"yes\", \"held\"]\n"),
        ("blocks/looked.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        (
            "../data/of_a_line/agent_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/agent_messages.toml"),
        ),
        (
            "../data/of_a_line/owner_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/owner_messages.toml"),
        ),
        (
            "../data/of_a_line/fyi_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/fyi_messages.toml"),
        ),
        RUNNING_BLOCK,
    ];
    let cells = [("mend", mend), ("check", check), ("look", look), ("land", land)];
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&cells),
        files: beside_with(&parts),
    };
    let mut has = has();
    has.sources.insert(driver::lot::LOT.to_string());
    has.sources.insert(flow::CONVERSATION.to_string());
    has.acts.insert("check".to_string());
    has.acts.insert("landable".to_string());
    compile(&source, &has).expect("the flow compiles")
}

/// A driver with the flows of this test whose project lets `most` works be in a lot. It does not read every work back
/// after each event, which the cases here do not check.
fn noticing(most: usize) -> H {
    let flows = vec![noticing_flow(), super::acting::keeper(), deliver()];
    let mut h = H::with_slots(flows, 8);
    h.checking = false;
    declare(&mut h, most);
    h
}

/// A work let on whose editing cell has run once, as a request to its line needs; its check is not yet given.
fn edited(h: &mut H, title: &str) -> (ItemNumber, WorkNumber) {
    let (item, work) = h.add_let_on(new_item(title, &[], "lots"));
    h.on(work, support::wrote("note", Outsider::Person, None));
    h.hands_in(work, &[("mended", None)]);
    (item, work)
}

/// A driver with one such work, alone in its lot, its check under way.
fn checking_one() -> (H, WorkNumber) {
    let mut h = noticing(1);
    let (_, work) = edited(&mut h, "checked");
    assert_eq!(check_runs(&h, work).len(), 1);
    (h, work)
}

fn notice(h: &H, work: WorkNumber) -> Option<String> {
    driver::conversation::merge_notice(h.d().work(work).expect("the work is held")).expect("the notice is read")
}

const RUNNING_NOTICE: &str = "Running. A request blocks it.";
const PASSED_NOTICE: &str = "Passed. A request blocks it.";

/// The verdict of the work's check as the engine records it, before the check hands it in.
fn verdict(h: &mut H, work: WorkNumber, outcome: work::LotOutcome) {
    let run = *check_runs(h, work).last().expect("the check has begun");
    let check = work::LotCheck {
        run,
        works: vec![work.0],
        commit: "c0ffee".to_string(),
        judged: "c0ffee".to_string(),
        outcome,
        steps: 1,
    };
    h.on(work, Event::LotChecked { check });
}

/// The work's check passes: its verdict is recorded and handed in.
fn passes(h: &mut H, work: WorkNumber) -> Vec<Todo> {
    verdict(h, work, work::LotOutcome::Passed);
    checked(h, work, "yes", None)
}

/// The architect asks the work's editing line for a change.
fn requests(h: &mut H, work: WorkNumber) -> Vec<Todo> {
    let request = Event::Talked {
        who: work::talk::Who::Architect,
        to: work::talk::Who::Line(EDITS.to_string()),
        after: 0,
        text: "Rename it before it merges.".to_string(),
    };
    h.on(work, request)
}

/// The message of this number among those to the editing line, as the latest run of the editing cell is given it.
fn given_to_the_editor(h: &H, work: WorkNumber, message: usize) -> String {
    let kept = h.d().work(work).expect("the work is held");
    let block: BlockId = "main_agent_messages".into();
    let records = &kept.work.records;
    let started = (records.started.iter())
        .rev()
        .find(|started| started.cell.0 == "mend")
        .expect("the editor has run");
    let at = (records.written.iter())
        .filter(|written| written.block == block)
        .nth(message)
        .expect("the message is kept")
        .at;
    engine::spoken::render(kept.flow, kept.work, &block, at, Some(started.at)).expect("the message is rendered")
}

// Fails where no notice is given while a check runs or between its pass and its merge, or one is given once the merge
// is under way.
#[test]
fn a_merge_notice_says_a_check_running_then_passed_and_nothing_once_the_merge_is_under_way() {
    let (mut h, work) = checking_one();
    assert_eq!(notice(&h, work).as_deref(), Some(RUNNING_NOTICE));
    // The verdict is recorded and not handed in: nothing has passed yet.
    verdict(&mut h, work, work::LotOutcome::Passed);
    assert_eq!(notice(&h, work).as_deref(), Some(RUNNING_NOTICE));
    assert_eq!(begun(&checked(&mut h, work, "yes", None)), [(work, "look")]);
    assert_eq!(notice(&h, work).as_deref(), Some(PASSED_NOTICE));
    // The merge is under way: no request is taken any more.
    assert_eq!(begun(&h.hands_in(work, &[])), [(work, "land")]);
    assert_eq!(notice(&h, work), None);
}

/// A check whose verdict is recorded as `outcome`, where one is, and handed in as `handed`, gives no notice.
fn no_notice_after(outcome: Option<work::LotOutcome>, handed: &str) {
    let (mut h, work) = checking_one();
    if let Some(outcome) = outcome {
        verdict(&mut h, work, outcome);
    }
    checked(&mut h, work, handed, None);
    assert_eq!(notice(&h, work), None, "{outcome:?} handed in {handed}");
}

// The two below fail where a check that did not pass, or whose pass is not both recorded and handed in, is said to
// have passed.
#[test]
fn a_held_or_failed_verdict_gives_no_merge_notice() {
    no_notice_after(Some(work::LotOutcome::Held), "held");
    no_notice_after(Some(work::LotOutcome::Failed { red: 1 }), "held");
}

#[test]
fn a_pass_handed_in_as_held_or_a_hand_in_with_no_verdict_gives_no_merge_notice() {
    no_notice_after(Some(work::LotOutcome::Passed), "held");
    no_notice_after(None, "yes");
}

// Fails where a pass of a candidate main has moved past, or a paused work's check, is noticed.
#[test]
fn a_pass_main_moved_past_and_a_paused_check_give_no_merge_notice() {
    let (mut h, work) = checking_one();
    passes(&mut h, work);
    h.outside("main", "Main is at 2.");
    assert_eq!(notice(&h, work), None, "main moved past the candidate");

    let (mut h, work) = checking_one();
    pauses(&mut h, work);
    assert_eq!(notice(&h, work), None, "paused");
}

// Fails where a work whose own commit passed before a later work of its lot failed is not told so, or the failing
// work is.
#[test]
fn a_passing_prefix_is_noticed_for_its_own_work_and_not_for_the_one_that_failed() {
    // Another work holds the turn while the two come to want it, so that they are then checked in one lot.
    let mut h = noticing(2);
    let (_, first) = h.add_let_on(new_item("first", &[], "lots"));
    h.outside("main", "Main is at 1.");
    let (_, a) = edited(&mut h, "a");
    let (_, b) = edited(&mut h, "b");
    passes(&mut h, first);
    h.hands_in(first, &[]);
    h.hands_in(first, &[("merged", None)]);
    assert_eq!(lists(&h, a).last(), Some(&listed(&[a, b])));
    // The lot's verdict: the first work's commit passed and the second's is the first that fails.
    verdict(&mut h, a, work::LotOutcome::Passed);
    verdict(&mut h, b, work::LotOutcome::Failed { red: b.0 });
    checked(&mut h, a, "yes", None);
    assert_eq!(notice(&h, a).as_deref(), Some(PASSED_NOTICE));
    // The work whose commit was the first to fail hands that in, and has no pass to be told.
    checked(&mut h, b, "held", None);
    assert_eq!(notice(&h, b), None);
}

// Fails where a request sent while the editor is at work is given the pass an earlier request displaced, or where the
// records read again from the store give the first request otherwise.
#[test]
fn a_request_to_an_editor_at_work_is_given_no_old_pass_and_the_first_reads_the_same_after_a_restart() {
    let (mut h, work) = checking_one();
    passes(&mut h, work);
    requests(&mut h, work);
    assert_eq!(begun(&h.hands_in(work, &[])), [(work, "mend")]);
    let first = given_to_the_editor(&h, work, 0);
    assert!(first.contains("Merge check passed."), "{first}");

    requests(&mut h, work);
    let second = given_to_the_editor(&h, work, 1);
    assert!(
        second.contains("Act on it.") && !second.contains("Merge check"),
        "{second}"
    );

    h.restart();
    assert_eq!(given_to_the_editor(&h, work, 0), first);
}

// Fails where the verdict of a check run before is taken for that of the run that handed in.
#[test]
fn a_check_run_again_that_records_no_verdict_is_not_noticed_by_the_verdict_before() {
    let (mut h, work) = checking_one();
    // The first run records a pass and hands it in as held, so no merge begins.
    verdict(&mut h, work, work::LotOutcome::Passed);
    checked(&mut h, work, "held", None);
    h.on(work, support::wrote("note", Outsider::Person, None));
    assert_eq!(begun(&h.hands_in(work, &[("mended", None)])), [(work, "check")]);
    assert_eq!(begun(&checked(&mut h, work, "yes", None)), [(work, "look")]);
    assert_eq!(check_runs(&h, work).len(), 2);
    assert_eq!(notice(&h, work), None);
}

// Fails where a check stopped as main moved under it is still said to run or to have passed.
#[test]
fn an_abandoned_check_gives_no_merge_notice() {
    let (mut h, work) = checking_one();
    h.outside("main", "Main is at 2.");
    assert!(stopped(&adopt_main(&mut h, work, "Main is at 1.")).contains(&work));
    assert_eq!(notice(&h, work), None);
}

// Fails where a request sent during a check whose pass main then moved past is told the check passed.
#[test]
fn a_request_delivered_after_main_moved_past_the_pass_says_only_that_the_check_was_running() {
    let (mut h, work) = checking_one();
    verdict(&mut h, work, work::LotOutcome::Passed);
    requests(&mut h, work);
    h.outside("main", "Main is at 2.");
    assert_eq!(begun(&checked(&mut h, work, "yes", None)), [(work, "mend")]);
    let given = given_to_the_editor(&h, work, 0);
    assert!(given.contains("Merge check running when sent."), "{given}");
}

// Fails where a request delivered after its check failed is said to have passed, or a check that passed later changes
// what the message said as it was given.
#[test]
fn a_request_sent_during_a_check_that_then_fails_says_only_that_it_was_running() {
    let (mut h, work) = checking_one();
    verdict(&mut h, work, work::LotOutcome::Failed { red: work.0 });
    requests(&mut h, work);
    assert_eq!(begun(&checked(&mut h, work, "held", None)), [(work, "mend")]);
    let running = "Merge check running when sent. Request blocks merge.";
    let given = given_to_the_editor(&h, work, 0);
    assert!(given.contains(running), "{given}");
    assert_eq!(begun(&h.hands_in(work, &[("mended", None)])), [(work, "check")]);
    passes(&mut h, work);
    assert_eq!(given_to_the_editor(&h, work, 0), given);
}

/// What became of the checked work before the follow-up was looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Outcome {
    Landed,
    FailedThenCancelled,
}

// The architect tracks an example that needs the checked work's result by its batch, during the check or after its
// pass: under the deliverable that needs it, depending on the checked work. Fails where either change holds the checked
// work back, has it checked again, or the follow-up is lost, doubled or said to the ended work when that work lands,
// fails and is then cancelled, and the driver is opened again.
fn a_follow_up_is_tracked(after_pass: bool, outcome: Outcome) {
    let mut h = noticing(1);
    let (root, architect) = super::acting::root(&mut h);
    let (item, work) = h.add_let_on(NewItem {
        under: vec![root],
        ..new_item("checked", &[], "lots")
    });
    // The deliverable is made of the checked work, so it waits for it.
    let (deliverable, _) = h.add(NewItem {
        under: vec![root],
        ..new_item("deliver", &[item], "deliver")
    });
    h.outside("main", "Main is at 1.");
    let case = format!("after the pass: {after_pass}, {outcome:?}");
    assert_eq!(check_runs(&h, work).len(), 1, "{case}");
    if after_pass {
        passes(&mut h, work);
    }

    let call = super::acting::asks_many(&mut h, architect, 1)[0];
    let add = driver::batch::BatchAct::Add(driver::batch::Adding {
        title: "Example".to_string(),
        level: "1".to_string(),
        flow: "deliver".to_string(),
        under: vec![driver::batch::Named::Item(deliverable)],
        ..Default::default()
    });
    let depend = driver::batch::BatchAct::Change {
        item: driver::batch::Named::Added(0),
        change: driver::batch::Changing::DependsOn(driver::batch::Named::Item(item)),
    };
    let batched = h.act_batch(architect, call, "Track the example apart.", vec![add, depend]);
    assert!(batched.made(), "{case}: {batched:?}");
    let follow_up = |h: &H| {
        let found: Vec<store::Item> = (h.d().works())
            .filter(|kept| kept.item.title == "Example")
            .map(|kept| kept.item.clone())
            .collect();
        assert_eq!(found.len(), 1, "{case}");
        found[0].clone()
    };
    let added = follow_up(&h).number;
    assert_eq!(follow_up(&h).depends_on, [item], "{case}");
    let depends_on = |h: &H, of: ItemNumber| {
        let found = h.d().works().find(|kept| kept.item.number == of);
        found.expect("the item has a work").item.depends_on.clone()
    };
    assert_eq!(depends_on(&h, item), [], "{case}");
    assert!(depends_on(&h, deliverable).contains(&added), "{case}");

    match outcome {
        Outcome::Landed => {
            if !after_pass {
                passes(&mut h, work);
            }
            h.hands_in(work, &[]);
            h.hands_in(work, &[("merged", None)]);
            assert_eq!(h.decision(work), Decision::Ended(End::Merged), "{case}");
        }
        Outcome::FailedThenCancelled => {
            checked(&mut h, work, "held", None);
            assert_eq!(follow_up(&h).depends_on, [item], "{case}: after the failed check");
            h.changes(vec![(item, Asked::Cancel)]).expect("the cancel is taken");
            assert_eq!(h.decision(work), Decision::Ended(End::Cancelled), "{case}");
        }
    }
    assert_eq!(check_runs(&h, work).len(), 1, "{case}: the check it had");
    h.restart();
    assert_eq!(follow_up(&h).number, added, "{case}");
    assert_eq!(follow_up(&h).depends_on, [item], "{case}");
    let talked = h.d().work(work).expect("the work is held").work.talked.len();
    assert_eq!(talked, 0, "{case}: nothing is said to the work");
}

#[test]
fn a_follow_up_tracked_during_a_check_leaves_the_checked_work_to_land() {
    a_follow_up_is_tracked(false, Outcome::Landed);
}

#[test]
fn a_follow_up_tracked_after_a_pass_leaves_the_checked_work_to_land() {
    a_follow_up_is_tracked(true, Outcome::Landed);
}

#[test]
fn a_follow_up_outlasts_a_failed_check_and_the_works_cancel() {
    a_follow_up_is_tracked(false, Outcome::FailedThenCancelled);
}

// The order of the incident on a real work: two works are checked in one lot, a request reaches each while the check's
// round runs, its verdict kept and not handed in, the first work's commit passes and the second's is the first that fails. The first hands its pass in and goes
// to its editor, which makes the list anew and stops the second's check before it hands in. Fails where the first
// work's editor is not told that its check passed, or the second's is told so.
#[test]
fn requests_during_a_lot_whose_second_work_fails_tell_each_editor_its_own_result() {
    let mut h = noticing(2);
    let (_, first) = h.add_let_on(new_item("first", &[], "lots"));
    h.outside("main", "Main is at 1.");
    let (_, a) = edited(&mut h, "a");
    let (_, b) = edited(&mut h, "b");
    passes(&mut h, first);
    h.hands_in(first, &[]);
    h.hands_in(first, &[("merged", None)]);
    assert_eq!(lists(&h, a).last(), Some(&listed(&[a, b])));
    verdict(&mut h, a, work::LotOutcome::Passed);
    verdict(&mut h, b, work::LotOutcome::Failed { red: b.0 });
    requests(&mut h, a);
    requests(&mut h, b);
    let todos = checked(&mut h, a, "yes", None);
    assert!(begun(&todos).contains(&(a, "mend")));
    assert!(stopped(&todos).contains(&b));
    let passed = given_to_the_editor(&h, a, 0);
    assert!(passed.contains("Merge check passed. Request blocks merge."), "{passed}");
    assert!(begun(&h.stops(b)).contains(&(b, "mend")));
    let failed = given_to_the_editor(&h, b, 0);
    assert!(
        failed.contains("Merge check running when sent. Request blocks merge."),
        "{failed}"
    );
}

/// A driver of [`noticing_flow`] alone, compiling no flow these cases do not use, with three works of one lot, their
/// checks under way. A request reaches only a line that has run, so the works at these places of the lot run their
/// editing cell once, which writes nothing; main is said to have moved after that, so the three checks are due at once
/// and the works are listed together, with no earlier holder of the turn to set up.
fn three_checking(spoken_to: &[usize]) -> (H, [(ItemNumber, WorkNumber); 3]) {
    let mut h = H::with_slots(vec![noticing_flow()], 8);
    h.checking = false;
    declare(&mut h, 3);
    let works = ["a", "b", "c"].map(|title| h.add_let_on(new_item(title, &[], "lots")));
    for &place in spoken_to {
        h.on(works[place].1, support::wrote("note", Outsider::Person, None));
        h.hands_in(works[place].1, &[]);
    }
    h.outside("main", "Main is at 1.");
    let [a, b, c] = works.map(|(_, work)| work);
    assert_eq!(lists(&h, a).last(), Some(&listed(&[a, b, c])));
    (h, works)
}

// A request to a work of a lot under check, before the verdict: its check is stopped, its editing cell runs, and once
// the stopped round has ended the others are listed anew, with a work that waited where one does, and their checks
// begin on that list. A case for each place in the lot, one to a test, as each sets up works of its own. Fails where
// the check goes on to its end, as the others then wait for a check that cannot merge this work.
fn a_request_takes_the_work_out_of_a_lot_under_check(member: usize, one_waits: bool) {
    let (mut h, works) = three_checking(&[member]);
    let [a, b, c] = works.map(|(_, work)| work);
    let waiting = one_waits.then(|| edited(&mut h, "waiting").1);
    let told = [a, b, c][member];
    let others: Vec<WorkNumber> = [a, b, c].into_iter().filter(|work| *work != told).collect();
    assert_eq!(stopped(&requests(&mut h, told)), [told]);
    let todos = h.stops(told);
    let listed_anew: Vec<WorkNumber> = others.iter().copied().chain(waiting).collect();
    let anew = listed(&listed_anew);
    for &work in &listed_anew {
        assert_eq!(lists(&h, work).last(), Some(&anew), "{work}");
    }
    assert_eq!(lists(&h, told).last(), Some(&listed(&[a, b, c])));
    let mut stops = stopped(&todos);
    stops.sort();
    assert_eq!(stops, others);
    let mut begins: Vec<(WorkNumber, &str)> = (waiting.map(|work| (work, "check")).into_iter())
        .chain([(told, "mend")])
        .collect();
    begins.sort();
    assert_eq!(begun_sorted(&todos), begins);
    for work in others {
        assert_eq!(begun(&h.stops(work)), [(work, "check")]);
    }
}

#[test]
fn a_request_to_the_first_work_of_a_lot_under_check_takes_it_out() {
    a_request_takes_the_work_out_of_a_lot_under_check(0, false);
}

#[test]
fn a_request_to_the_middle_work_of_a_lot_under_check_takes_it_out() {
    a_request_takes_the_work_out_of_a_lot_under_check(1, true);
}

#[test]
fn a_request_to_the_last_work_of_a_lot_under_check_takes_it_out() {
    a_request_takes_the_work_out_of_a_lot_under_check(2, false);
}

// A message that asks for nothing, and a hold of an item with no message, leave a lot's checks and its list as they
// were. Fails where every message, or a hold, takes a work out of a lot under check.
#[test]
fn a_message_that_asks_for_nothing_and_a_hold_leave_a_lots_checks_as_they_were() {
    let (mut h, works) = three_checking(&[1]);
    let [a, b, c] = works.map(|(_, work)| work);
    let fyi = Event::Fyi {
        who: work::talk::Who::Architect,
        to: work::talk::Who::Line(EDITS.to_string()),
        after: 0,
        text: "Main has a new tool.".to_string(),
    };
    assert_eq!(stopped(&h.on(b, fyi)), Vec::<WorkNumber>::new());
    let (held, todos) = h.change(works[2].0, store::ItemChange::Hold(Some("Not yet.".to_string())));
    assert!(held);
    assert_eq!(stopped(&todos), Vec::<WorkNumber>::new());
    for work in [a, b, c] {
        assert_eq!(lists(&h, work).last(), Some(&listed(&[a, b, c])), "{work}");
    }
}

// A work checked alone is stopped by a request as one of a larger lot is, and a work waiting then takes the turn. Fails
// where the work keeps the turn to the end of a check that cannot merge it.
#[test]
fn a_request_to_a_work_checked_alone_stops_its_check_and_the_work_waiting_takes_the_turn() {
    let mut h = H::with_slots(vec![noticing_flow()], 8);
    h.checking = false;
    declare(&mut h, 1);
    let (_, a) = edited(&mut h, "a");
    let (_, b) = edited(&mut h, "b");
    assert_eq!(stopped(&requests(&mut h, a)), [a]);
    let mut begins = [(a, "mend"), (b, "check")];
    begins.sort();
    assert_eq!(begun_sorted(&h.stops(a)), begins);
}

// Once the verdict has named the second work as the first that fails, the first is being completed and merged: a request
// to the failing work, or to one after it, stops no round and writes no list, so that the first lands on this check.
// The failing work takes the request once its round has ended. Fails where the request stops a round, as the new list would stop the first work's
// merge and have it checked again.
#[test]
fn a_request_to_the_failing_work_or_one_after_it_leaves_the_works_before_it_to_land() {
    let (mut h, works) = three_checking(&[1, 2]);
    let [a, b, c] = works.map(|(_, work)| work);
    verdict(&mut h, b, work::LotOutcome::Failed { red: b.0 });
    verdict(&mut h, c, work::LotOutcome::Failed { red: b.0 });
    for told in [b, c] {
        assert_eq!(stopped(&requests(&mut h, told)), Vec::<WorkNumber>::new(), "{told}");
    }
    for work in [a, b, c] {
        assert_eq!(lists(&h, work).last(), Some(&listed(&[a, b, c])), "{work}");
    }
    assert_eq!(begun(&passes(&mut h, a)), [(a, "look")]);
    assert_eq!(begun(&h.hands_in(a, &[])), [(a, "land")]);
    assert_eq!(stopped(&h.hands_in(a, &[("merged", None)])), Vec::<WorkNumber>::new());
    // The request is taken once the failing work's round has ended.
    assert!(begun(&checked(&mut h, b, "held", None)).contains(&(b, "mend")));
}

/// The owner asks the work's editing line for a change.
fn owner_requests(h: &mut H, work: WorkNumber) -> Vec<Todo> {
    let request = Event::Talked {
        who: work::talk::Who::Owner,
        to: work::talk::Who::Line(EDITS.to_string()),
        after: 0,
        text: "Rename it before it merges.".to_string(),
    };
    h.on(work, request)
}

// The owner's message turns a work at once, after the verdict too: it stops the failing work's round, which stays open
// while the first is merged, and once that round has ended the lot is listed anew and the first work's merge is
// stopped. An agent's message waits instead. Fails where a judged check is spared from the owner's words.
#[test]
fn the_owners_message_to_the_failing_work_stops_its_judged_check() {
    let (mut h, works) = three_checking(&[1]);
    let [a, b, c] = works.map(|(_, work)| work);
    verdict(&mut h, b, work::LotOutcome::Failed { red: b.0 });
    verdict(&mut h, c, work::LotOutcome::Failed { red: b.0 });
    assert_eq!(begun(&passes(&mut h, a)), [(a, "look")]);
    assert_eq!(begun(&h.hands_in(a, &[])), [(a, "land")]);
    assert_eq!(stopped(&owner_requests(&mut h, b)), [b]);
    let then = stopped(&h.stops(b));
    assert!(then.contains(&a), "{then:?}");
    assert_eq!(lists(&h, a).last(), Some(&listed(&[a, c])));
}

#[test]
fn turnover_during_a_pause_drains_the_unanswered_push() {
    let mut h = H::with_slots(vec![lots_flow(), super::mq::batches()], 8);
    declare(&mut h, 1);
    let (_, w) = h.add_let_on(new_item("change", &[], "lots"));
    h.outside("main", "Main is at 1.");
    checked(&mut h, w, "yes", None);
    h.on(w, sent());
    let wait = fails(&mut h, w);
    pauses(&mut h, w);
    let root = super::mq::add_root(&mut h, "batch");
    super::mq::enable(&mut h);
    h.outside("main", "Main is at 2.");
    assert!(!driver::mq::batches(
        h.d().work(root).unwrap().flow,
        h.d().work(root).unwrap().work
    ));
    h.let_on(w);
    checked(&mut h, w, "yes", None);
    assert_eq!(begun(&h.answer(w, wait)), [(w, "land")]);
    h.on(
        w,
        Event::MergeSettled {
            pull: 7,
            checked: "c0ffee".into(),
            landed: true,
        },
    );
    if h.decision(w) != Decision::Ended(End::Merged) {
        h.hands_in(w, &[("merged", None)]);
    }
    assert_eq!(h.decision(w), Decision::Ended(End::Merged));
    assert!(driver::mq::batches(
        h.d().work(root).unwrap().flow,
        h.d().work(root).unwrap().work
    ));
}
