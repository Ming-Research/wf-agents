//! A work that main keeps sending back merges before the others of its project: once its content is done and main has
//! failed to merge into it the flow's number of times, no other work of the project begins a lot, until it has merged,
//! the flow's time is over, or it cannot go on. The driver writes each beginning and end into the work.

use std::collections::BTreeSet;

use decide::{BlockId, Decision, Waited};
use driver::Asked;
use flow::{Compiled, Source, compile};
use store::ItemChange;

use super::lots::{begun, declare, kept_from, listed, lists, pauses};
use super::*;

/// The block the driver writes into the work that merges first.
const FIRST: &str = "merge_first";
/// The longest a work of the test flow merges first, in milliseconds.
const LONGEST: u64 = 60 * 60 * 1000;

/// An agent's cell that mends the work as a note asks and says whether its content is done, then the check and the
/// merge, which take the turn. A work merges first after `conflicts` conflicts, for at most an hour.
fn first_flow(conflicts: usize) -> Compiled {
    let flow = r#"
        name = "lots"
        order = ["mend", "check", "land"]
        [limits]
        runs = 20
        returns = 2
        calls = 3
        leaves = 3
        [merge_first]
        conflicts = CONFLICTS
        minutes = 60
        done = { block = "mended", value = "yes" }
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
        requires = { mended = "go" }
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
        ("blocks/mended.toml", "values = [\"yes\", \"go\"]\n"),
        ("blocks/main.toml", "from = \"main\"\n"),
        (
            "blocks/lot.toml",
            "from = \"lot\"\nstops_acts = true\nwrites = { text = \"Together: {works}.\", between = \", \" }\n",
        ),
        (
            "blocks/merge_first.toml",
            "from = \"merge_first\"\nshown = true\nvalues = [\"open\", \"timeout\", \"stopped\"]\nwrites = { open = \
             \"First, for {minutes} minutes.\", timeout = \"Out of time.\", stopped = \"Cannot go on.\" }\n",
        ),
        ("blocks/verdict.toml", "values = [\"yes\", \"held\"]\n"),
        ("blocks/merged.toml", "shown = true\n"),
        RUNNING_BLOCK,
    ];
    let source = Source {
        flow: flow.replace("CONFLICTS", &conflicts.to_string()),
        cells: test_support::texts(&[("mend", mend), ("check", check), ("land", land)]),
        files: beside_with(&parts),
    };
    let mut has = has();
    has.sources.insert(driver::lot::LOT.to_string());
    has.sources.insert(flow::MERGE_FIRST.to_string());
    has.acts.insert("check".to_string());
    compile(&source, &has).expect("the flow compiles")
}

/// A driver with this many works of the test flow let on, whose project lets `most` works be in a lot; one conflict
/// after its content is done makes a work merge first.
fn works(count: usize, most: usize) -> (H, Vec<(ItemNumber, WorkNumber)>) {
    works_needing(1, count, most)
}

/// As [`works`], where it takes `conflicts` of them.
fn works_needing(conflicts: usize, count: usize, most: usize) -> (H, Vec<(ItemNumber, WorkNumber)>) {
    let mut h = H::with_slots(vec![first_flow(conflicts)], 8);
    // The harness checks the driver against its store after every step, which costs most of a test's time: the setting up
    // goes without, and the steps the tests are of are checked.
    h.checking = false;
    declare(&mut h, most);
    let added = (0..count)
        .map(|n| h.add_let_on(new_item(&format!("work {n}"), &[], "lots")))
        .collect();
    h.checking = true;
    (h, added)
}

/// A note sends the work to its agent.
fn asked(h: &mut H, work: WorkNumber) -> Vec<Todo> {
    h.on(work, support::wrote("note", decide::Outsider::Person, None))
}

/// The work's agent runs a round whose start found main in conflict, and says its content is done.
fn conflicts(h: &mut H, work: WorkNumber) {
    asked(h, work);
    let (run, ..) = h.round(work);
    h.on(
        work,
        Event::MainConflicted {
            run,
            main: "c0ffee".to_string(),
            files: vec!["src/lib.rs".to_string()],
        },
    );
    h.hands_in(work, &[("mended", Some("yes"))]);
}

/// The work has the conflicts that make it merge first where one does: one before its content was done, which does not
/// count, and one after.
fn kept_out(h: &mut H, work: WorkNumber) {
    let checking = h.checking;
    h.checking = false;
    conflicts(h, work);
    h.checking = checking;
    conflicts(h, work);
}

/// The work's agent sends it to its check.
fn go(h: &mut H, work: WorkNumber) -> Vec<Todo> {
    asked(h, work);
    h.hands_in(work, &[("mended", Some("go"))])
}

fn is_first(h: &H, work: WorkNumber) -> bool {
    h.d().merges_first_until(work).is_some()
}

/// The values the driver has written of the work's merging first, in order.
fn said(h: &H, work: WorkNumber) -> Vec<String> {
    let kept = h.d().work(work).expect("the work is held");
    let block: BlockId = FIRST.into();
    (kept.work.records.written.iter())
        .filter(|written| written.block == block)
        .filter_map(|written| written.value.clone())
        .collect()
}

/// The work's check passes it and its merge lands.
fn lands(h: &mut H, work: WorkNumber) -> Vec<Todo> {
    h.returns(work, support::hands_in(&[("verdict", Some("yes"))]));
    h.hands_in(work, &[("merged", None)])
}

// Each take-in of main that conflicts is kept with its run, main's head and the files, once for each run. The work
// merges first at the second conflict after its content was done, and not before: one conflict before the verdict and
// one after do not make it. Fails where a conflict is kept twice or not at all, or where the count begins before the
// content was done.
#[test]
fn a_work_merges_first_at_the_flows_number_of_conflicts_after_its_content_was_done() {
    let (mut h, added) = works_needing(2, 1, 3);
    let a = added[0].1;
    conflicts(&mut h, a);
    conflicts(&mut h, a);
    assert!(!is_first(&h, a), "one conflict after the content was done");
    asked(&mut h, a);
    let (run, ..) = h.round(a);
    let conflict = Event::MainConflicted {
        run,
        main: "decade".to_string(),
        files: vec!["src/lib.rs".to_string(), "README.md".to_string()],
    };
    h.on(a, conflict.clone());
    assert!(is_first(&h, a));
    assert_eq!(said(&h, a), ["open"]);
    h.on(a, conflict);
    let kept = h.d().work(a).expect("the work is held");
    let conflicts: Vec<_> = (kept.work.main_conflicts.iter())
        .map(|c| (c.run, c.main.clone(), c.files.len()))
        .collect();
    assert_eq!(conflicts.len(), 3, "once for each run: {conflicts:?}");
    assert_eq!(conflicts[2], (run, "decade".to_string(), 2));
}

// One work of a project merges first at a time, and no other work begins a lot until it has merged: a second that comes
// to the number waits for it, and merges first once it has merged. Fails where both are said to merge first, where the
// second begins its check, or where an end is written for the first beside its merge.
#[test]
fn one_work_of_a_project_merges_first_and_the_others_wait_until_it_has_merged() {
    let (mut h, added) = works(2, 3);
    h.checking = false;
    let [a, b] = [added[0].1, added[1].1];
    kept_out(&mut h, a);
    kept_out(&mut h, b);
    assert!(is_first(&h, a));
    assert!(!is_first(&h, b));
    assert_eq!(said(&h, b), Vec::<String>::new());
    assert_eq!(begun(&go(&mut h, b)), []);
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(begun(&go(&mut h, a)), [(a, "check")]);
    assert_eq!(lists(&h, a), [listed(&[a])]);
    let todos = lands(&mut h, a);
    assert_eq!(begun(&todos), [(b, "check")]);
    assert_eq!(said(&h, a), ["open"], "its end is the work's end");
    assert!(!is_first(&h, a));
    assert!(is_first(&h, b));
    // The store is compared with the driver once, as the test ends ([`H`]'s drop).
    h.checking = true;
}

// A work that has not merged when its time is over merges first no more, and the others take the turn; it does again
// only once it has had the number of conflicts anew. Fails where the window stays, or opens again at once or at one
// conflict.
#[test]
fn a_work_out_of_time_merges_first_again_only_after_as_many_conflicts_anew() {
    let (mut h, added) = works_needing(2, 2, 3);
    h.checking = false;
    let [a, b] = [added[0].1, added[1].1];
    kept_out(&mut h, a);
    conflicts(&mut h, a);
    go(&mut h, b);
    let until = h.d().merges_first_until(a).expect("it merges first");
    assert_eq!(
        h.d().wake().map(|wake| wake.at),
        Some(until),
        "the driver wakes as the window runs out"
    );
    let todos = h.tick(until, None);
    assert_eq!(said(&h, a), ["open", "timeout"]);
    assert_eq!(begun(&todos), [(b, "check")]);
    conflicts(&mut h, a);
    assert!(!is_first(&h, a));
    conflicts(&mut h, a);
    assert!(is_first(&h, a));
    // The store is compared with the driver once, as the test ends ([`H`]'s drop).
    h.checking = true;
}

// A work its own pause holds keeps no other waiting, and once let on merges first again with the conflicts counted so
// far. Fails where the others wait for a paused work, or where it needs new conflicts.
#[test]
fn a_paused_work_stops_merging_first_and_does_again_once_let_on() {
    let (mut h, added) = works(2, 3);
    let [a, b] = [added[0].1, added[1].1];
    kept_out(&mut h, a);
    go(&mut h, b);
    let todos = pauses(&mut h, a);
    assert_eq!(said(&h, a), ["open", "stopped"]);
    assert_eq!(begun(&todos), [(b, "check")]);
    h.let_on(a);
    assert_eq!(said(&h, a), ["open", "stopped", "open"]);
}

// A work whose item is closed while it neither has nor wants the turn keeps no other waiting. Fails where the others
// still wait for it.
#[test]
fn a_close_of_a_work_outside_the_merge_queue_ends_its_window() {
    let (mut h, added) = works(2, 3);
    let [(ia, a), (_, b)] = [added[0], added[1]];
    kept_out(&mut h, a);
    go(&mut h, b);
    let todos = h.close(ia);
    assert_eq!(said(&h, a), ["open", "stopped"]);
    assert_eq!(begun(&todos), [(b, "check")]);
}

// A work closed while it holds the turn keeps its window and goes on to merge, and the others take the turn once it has.
// Fails where the window ends, or the work does not merge.
#[test]
fn a_close_of_a_work_in_the_merge_queue_leaves_its_window_until_it_has_merged() {
    let (mut h, added) = works(2, 3);
    h.checking = false;
    let [(ia, a), (_, b)] = [added[0], added[1]];
    kept_out(&mut h, a);
    go(&mut h, a);
    go(&mut h, b);
    h.close(ia);
    assert_eq!(said(&h, a), ["open"]);
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(begun(&lands(&mut h, a)), [(b, "check")]);
    // The store is compared with the driver once, as the test ends ([`H`]'s drop).
    h.checking = true;
}

// The same of a work put on hold while it holds the turn.
#[test]
fn a_hold_of_a_work_in_the_merge_queue_leaves_its_window_until_it_has_merged() {
    let (mut h, added) = works(2, 3);
    let [(ia, a), (_, b)] = [added[0], added[1]];
    h.checking = false;
    kept_out(&mut h, a);
    go(&mut h, a);
    go(&mut h, b);
    h.checking = true;
    h.change(ia, ItemChange::Hold(Some("Not yet.".to_string())));
    assert_eq!(said(&h, a), ["open"]);
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(begun(&lands(&mut h, a)), [(b, "check")]);
}

// A work merges first of its own project alone: a work of another project takes its turn, and another of that project
// merges first at the same time. Fails where the window holds back or keeps out the works of every project.
#[test]
fn a_work_merges_first_of_its_own_project_alone() {
    let (mut h, added) = works(1, 3);
    h.checking = false;
    let a = added[0].1;
    let [b, c] = ["free", "kept out"].map(|title| {
        let other = driver::NewItem {
            project: "two".to_string(),
            ..new_item(title, &[], "lots")
        };
        h.add_let_on(other).1
    });
    kept_out(&mut h, a);
    assert_eq!(begun(&go(&mut h, b)), [(b, "check")]);
    kept_out(&mut h, c);
    assert!(is_first(&h, a));
    assert!(is_first(&h, c));
    // The store is compared with the driver once, as the test ends ([`H`]'s drop).
    h.checking = true;
}

// A work put on hold, with its item, while it neither has nor wants the turn keeps no other waiting. Fails where the
// others still wait for it.
#[test]
fn a_work_put_on_hold_stops_merging_first() {
    let (mut h, added) = works(2, 3);
    let [(ia, a), (_, b)] = [added[0], added[1]];
    kept_out(&mut h, a);
    go(&mut h, b);
    let (_, todos) = h.change(ia, ItemChange::Hold(Some("Not yet.".to_string())));
    assert_eq!(said(&h, a), ["open", "stopped"]);
    assert_eq!(begun(&todos), [(b, "check")]);
}

// A driver opened again holds every item: a work then in the merge queue goes on to merge, and keeps its window. Fails
// where the window ends.
#[test]
fn a_driver_opened_again_and_held_keeps_the_window_of_a_work_in_the_merge_queue() {
    let (mut h, added) = works(1, 3);
    let a = added[0].1;
    kept_out(&mut h, a);
    go(&mut h, a);
    h.reopen();
    assert_eq!(said(&h, a), ["open"]);
    assert!(is_first(&h, a));
}

// A work that is cancelled keeps no other waiting. Fails where the others still wait for it.
#[test]
fn a_cancelled_work_merges_first_no_more() {
    let (mut h, added) = works(2, 3);
    let [(ia, a), (_, b)] = [added[0], added[1]];
    kept_out(&mut h, a);
    go(&mut h, b);
    let todos = h.changes(vec![(ia, Asked::Cancel)]).expect("the cancel is taken").1;
    assert_eq!(begun(&todos), [(b, "check")]);
    assert!(!is_first(&h, a));
}

// A cancel ends the window for good: the work reopened after the window's time would have run out begins a window anew,
// with a new beginning in its records, and nothing says it did not merge in time. Fails where the old window goes on.
#[test]
fn a_cancelled_work_reopened_merges_first_from_a_new_beginning() {
    let (mut h, added) = works(1, 3);
    let (ia, a) = added[0];
    kept_out(&mut h, a);
    let before = h.d().merges_first_until(a).expect("it merges first");
    let cancelled = h.changes(vec![(ia, Asked::Cancel)]).expect("the cancel is taken").1;
    h.released(cancelled);
    h.clock += 2 * LONGEST;
    h.changes(vec![(ia, Asked::Reopen)]).expect("the reopen is taken");
    assert_eq!(said(&h, a), ["open", "open"]);
    let until = h.d().merges_first_until(a).expect("it merges first again");
    assert!(
        until.0 >= before.0 + 2 * LONGEST,
        "{until:?} is counted from the new beginning"
    );
}

// A work the engine holds at fault keeps no other waiting, and its records say its window ended then, so that the old
// window does not go on once the fault is cleared. Fails where no end is written, or the others still wait.
#[test]
fn a_work_held_at_fault_has_its_window_ended_in_its_records() {
    let (mut h, added) = works(2, 3);
    let [a, b] = [added[0].1, added[1].1];
    kept_out(&mut h, a);
    go(&mut h, b);
    h.arm(Plan::Diverge { n: 1 });
    let now = h.now();
    let paused = h
        .dm()
        .pause_unsaved(now, a, &divergence(), "engine")
        .expect("the driver goes on");
    // The driver's own write is beside what the harness keeps of what was asked of the store.
    h.checking = false;
    let mut todos = paused.todos;
    todos.extend(h.tick(Time(h.clock + 1), None));
    assert_eq!(said(&h, a), ["open", "stopped"]);
    assert_eq!(begun(&todos), [(b, "check")]);
}

// Where the store does not take the end of a work held at fault, the driver stops with the store's fault: the window is
// not left to go on unsaid once the fault is cleared. Fails where the driver goes on.
#[test]
fn the_driver_stops_where_the_store_does_not_take_the_end_of_a_faulted_works_window() {
    let (mut h, added) = works(1, 3);
    let a = added[0].1;
    kept_out(&mut h, a);
    h.arm(Plan::DivergeThenFail);
    h.checking = false;
    let now = h.now();
    let paused = h.dm().pause_unsaved(now, a, &divergence(), "engine");
    assert_eq!(paused, Err(driver::Fault::Store(failure())));
}

// The time bar reads a wait for a work that merges first from the records of the time, as the walk does: while the first
// does not yet want the turn, the work that has waited longest waits for it too. Fails where the bar gives the turn to
// whoever waited longest, and draws that one as waiting for nothing.
#[test]
fn the_time_bar_reads_a_wait_for_the_first_from_the_records_of_the_time() {
    let (mut h, added) = works(2, 3);
    let [a, b] = [added[0].1, added[1].1];
    kept_out(&mut h, a);
    go(&mut h, b);
    let wanted = Time(h.clock);
    let waits = h.decision(b);
    assert!(
        matches!(&waits, Decision::Wait { on, .. }
            if matches!(on[..], [Waited::Turn(turn)] if turn.holder == a.0 && turn.first)),
        "the second waits for the first: {waits:?}"
    );
    let driver = h.d();
    let turns: Vec<(WorkNumber, Vec<work::TurnSpan>)> = (driver.turn_spans().into_iter())
        .map(|(_, work, spans)| (work, spans))
        .collect();
    let now = Time(h.clock + 1000);
    let kept = driver.work(b).expect("the work is there");
    let stretches = driver::time::stretches_to(
        &kept,
        driver.retired_spans(),
        driver.stop_spans(),
        &driver.outside_spans(),
        driver::time::lent(&turns),
        now,
        Some(now),
        &mut driver::time::Decided::default(),
    );
    let waited: Vec<work::Went> = (stretches.iter())
        .filter(|s| s.from >= wanted && !matches!(s.went, work::Went::Model | work::Went::Tools))
        .map(|s| s.went)
        .collect();
    assert_eq!(waited, [work::Went::Turn]);
}

// A driver opened again with its works going on holds the window it had. Fails where the window is lost or begun anew.
#[test]
fn a_driver_opened_again_with_its_works_going_on_holds_the_window() {
    let (mut h, added) = works(2, 3);
    let [a, b] = [added[0].1, added[1].1];
    kept_out(&mut h, a);
    go(&mut h, b);
    let until = h.d().merges_first_until(a);
    let now = h.now();
    h.dm()
        .ask_to_stop(now, true, store::OnRestart::GoOn)
        .expect("the next start lets works go on");
    h.reopen_with_the_works_going_on();
    assert_eq!(h.d().merges_first_until(a), until);
    assert_eq!(said(&h, a), ["open"]);
    assert_eq!(kept_from(&h, b), Some(a));
}

// A driver opened again holds every item: a work then outside the merge queue stops merging first, and does again once
// its item is opened. Fails where the held work keeps the window, or does not get it back.
#[test]
fn a_driver_opened_again_and_held_ends_the_window_until_the_item_is_opened() {
    let (mut h, added) = works(1, 3);
    let a = added[0].1;
    kept_out(&mut h, a);
    h.restart();
    assert_eq!(said(&h, a), ["open", "stopped", "open"]);
    assert!(is_first(&h, a));
}

// What is told of merging first is its beginning and its end, each at its time, and nothing before the time asked from.
// Fails where one is missing, told twice, or told again from a later time.
#[test]
fn each_beginning_and_end_is_told_once_from_its_time() {
    let (mut h, added) = works(1, 3);
    let a = added[0].1;
    kept_out(&mut h, a);
    pauses(&mut h, a);
    let all = h.d().merge_first_said_since(Time(0));
    let told: BTreeSet<_> = all.iter().map(|s| (s.work, s.words.clone())).collect();
    assert_eq!(all.len(), 2);
    let ends: Vec<bool> = all.iter().map(|s| s.until.is_some()).collect();
    assert_eq!(ends, [true, false], "the beginning names its latest end, the end none");
    assert_eq!(
        told,
        BTreeSet::from([
            (a, "First, for 60 minutes.".to_string()),
            (a, "Cannot go on.".to_string())
        ])
    );
    let after = Time(all.iter().map(|s| s.at.0).max().expect("two are told") + 1);
    assert_eq!(h.d().merge_first_said_since(after).len(), 0);
}

// A work that reaches a limit cannot go on until a person lets it, so it keeps no other waiting (the module's own rule:
// the others wait until it has merged, its time is over, or it cannot go on). Fails where the others still wait for a
// work that only a person can move.
#[test]
fn a_work_held_at_a_limit_keeps_no_other_waiting() {
    let (mut h, added) = works(2, 3);
    h.checking = false;
    let [a, b] = [added[0].1, added[1].1];
    kept_out(&mut h, a);
    go(&mut h, b);
    asked(&mut h, a);
    let limit = h.at_limit_writing(a, "verdict");
    assert_eq!(
        kept_from(&h, b),
        None,
        "the first waits for a person: {:?}",
        said(&h, a)
    );
    assert!(begun(&h.d().pending()).contains(&(b, "check")));
    // Let past the limit, it merges first again with the conflicts counted so far.
    h.answer(a, limit);
    assert_eq!(said(&h, a), ["open", "stopped", "open"]);
    // The store is compared with the driver once, as the test ends ([`H`]'s drop).
    h.checking = true;
}

// A work that waits for the owner's answer keeps its window, so that the others do not merge meanwhile and main does
// not keep it out again once it is answered. Fails where the others take the turn.
#[test]
fn a_work_waiting_for_the_owners_answer_keeps_its_window() {
    let (mut h, added) = works(2, 3);
    let [a, b] = [added[0].1, added[1].1];
    kept_out(&mut h, a);
    go(&mut h, b);
    asked(&mut h, a);
    let mut came = support::hands_in(&[]);
    came.said.questions = vec![super::happened::question("scope", true)];
    let todos = h.returns(a, came);
    assert_eq!(said(&h, a), ["open"]);
    assert_eq!(kept_from(&h, b), Some(a));
    assert_eq!(begun(&todos), []);
}

// A work closed while it holds the turn keeps its window only while it goes on to merge: once it leaves the queue, here
// sent back to mend, which a closed work does not run, it stops merging first and the others take the turn. Fails where
// the window stays with a work that is no longer in the queue.
#[test]
fn a_closed_work_that_leaves_the_merge_queue_stops_merging_first() {
    let (mut h, added) = works(2, 3);
    h.checking = false;
    let [(ia, a), (_, b)] = [added[0], added[1]];
    kept_out(&mut h, a);
    go(&mut h, a);
    go(&mut h, b);
    h.close(ia);
    asked(&mut h, a);
    h.hands_in(a, &[("verdict", Some("yes"))]);
    assert_eq!(said(&h, a), ["open", "stopped"]);
    assert!(begun(&h.d().pending()).contains(&(b, "check")));
    // The store is compared with the driver once, as the test ends ([`H`]'s drop).
    h.checking = true;
}
