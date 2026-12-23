//! Other works: an item waits before its first cell until every item it depends on has ended, a
//! dependency on a cancelled item holding as one on a merged item does, and a work that has started waits where it
//! stands for one it came to depend on. That those items have ended so reaches the work
//! as its dependencies block, which the driver writes as the item is added, in the very call in which the last of them
//! ends, and, on opening, wherever the block and what it stands for have come apart.

use driver::{Asked, MERGED, NewItem, WAITING};
use flow::Compiled;
use store::{ItemChange, Storage};

use super::*;

/// Takes the work through until its merge's round is under way.
fn to_merge(h: &mut H, work: WorkNumber) {
    for _ in 0..20 {
        let (_, cell, ..) = h.round(work);
        if cell == "merge" {
            return;
        }
        let kept = h.d().work(work).expect("the work is there");
        let came = proper(kept.flow, &cell);
        h.returns(work, came);
    }
    panic!("the work never reached its merge");
}

#[test]
fn an_item_waits_before_its_first_cell_until_the_one_it_depends_on_merges_and_starts_in_that_very_call() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    assert_eq!(h.dependencies(wb).as_deref(), Some(WAITING));
    // Opened, it brings the item it depends on into the running scope, which begins.
    assert_eq!(rounds(&h.let_on(wb)), [(wa, "draft".to_string(), 1)]);
    assert_eq!(h.decision(wb), waits_for_dependencies("write"));
    to_merge(&mut h, wa);
    assert_eq!(h.decision(wb), waits_for_dependencies("write"));
    // What the merged work held is let go as it merges.
    let todos = h.hands_in(wa, &[("merged", None)]);
    assert_eq!(h.decision(wa), Decision::Ended(End::Merged));
    assert_eq!(rounds(&h.released(todos)), [(wb, "write".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
}

// An item may depend on an item of another project: it uses that item's result, and waits for it to merge into its
// own project's main as it would for one of its own project.
#[test]
fn a_started_work_given_a_dependency_ends_its_round_waits_where_it_stands_and_goes_on_when_it_merges() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (b, wb) = h.add(new_item("b", &[], "judged"));
    h.let_on(wb);
    assert_eq!(h.round(wb).1, "write");
    // The dependency is added while its round is under way: the round is not touched, and the item it comes to depend
    // on comes into the running scope with it, and begins.
    let (made, todos) = h.change(b, ItemChange::DependsOn(a));
    assert!(made);
    assert_eq!(rounds(&todos), [(wa, "draft".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(WAITING));
    assert!(matches!(h.decision(wb), Decision::Busy { .. }), "{:?}", h.decision(wb));
    // The round ends as it would, and no round begins: the work waits at the cell it would run.
    let kept = h.d().work(wb).expect("the work is there");
    let came = proper(kept.flow, "write");
    assert_eq!(h.returns(wb, came), vec![]);
    assert_eq!(h.decision(wb), waits_for_dependencies("judge"));
    assert_eq!(h.d().items_waited_for(wb), [a]);
    // The one it waits for merges: the work goes on at that cell, and the cell before it is not run again.
    let todos = h.through(wa);
    assert_eq!(rounds(&todos), [(wb, "judge".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    let cells: Vec<String> = (h.d().work(wb).expect("the work is there").work.records.started.iter())
        .map(|s| s.cell.to_string())
        .collect();
    assert_eq!(cells, ["write", "judge"]);
}

#[test]
fn a_started_work_waits_for_each_item_it_depends_on_and_goes_on_where_it_stands_once_the_last_is_merged_or_cancelled() {
    let mut h = H::new();
    let (a1, wa1) = h.add(new_item("a1", &[], "short"));
    let (a2, _) = h.add(new_item("a2", &[], "short"));
    // On hold, the second begins nothing though the item that comes to depend on it runs.
    assert!(h.change(a2, ItemChange::Hold(Some("Not yet.".to_string()))).0);
    let (b, wb) = h.add(new_item("b", &[], "judged"));
    h.let_on(wb);
    let (made, todos) = h.change(b, ItemChange::DependsOn(a1));
    assert!(made);
    assert_eq!(rounds(&todos), [(wa1, "draft".to_string(), 1)]);
    assert_eq!(h.change(b, ItemChange::DependsOn(a2)), (true, vec![]));
    let kept = h.d().work(wb).expect("the work is there");
    let came = proper(kept.flow, "write");
    assert_eq!(h.returns(wb, came), vec![]);
    assert_eq!(h.decision(wb), waits_for_dependencies("judge"));
    assert_eq!(h.d().items_waited_for(wb), [a1, a2]);
    // One has merged: the work waits for the other, and begins nothing.
    let todos = h.through(wa1);
    assert!(rounds(&todos).is_empty(), "{:?}", rounds(&todos));
    assert_eq!(h.dependencies(wb).as_deref(), Some(WAITING));
    assert_eq!(h.decision(wb), waits_for_dependencies("judge"));
    assert_eq!(h.d().items_waited_for(wb), [a2]);
    // The other is cancelled, which holds as a merge does: the work goes on at the cell it stood at.
    let (_, todos) = h.changes(vec![(a2, Asked::Cancel)]).expect("a2 is cancelled");
    let todos = h.released(todos);
    assert_eq!(rounds(&todos), [(wb, "judge".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    let cells: Vec<String> = (h.d().work(wb).expect("the work is there").work.records.started.iter())
        .map(|s| s.cell.to_string())
        .collect();
    assert_eq!(cells, ["write", "judge"]);
}

#[test]
fn the_block_of_a_work_that_depends_on_nothing_says_so_and_lists_a_dependency_added_after_it_started() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (b, wb) = h.add(new_item("b", &[], "judged"));
    assert_eq!(versions_of(&h, wb), [version(MERGED, "It depends on no item.")]);
    h.let_on(wb);
    assert_eq!(h.round(wb).1, "write");
    // The dependency comes while the work's round is under way: the block lists it, open, beside the value it now has.
    assert!(h.change(b, ItemChange::DependsOn(a)).0);
    let kept = h.d().work(wb).expect("the work is there");
    let came = proper(kept.flow, "write");
    assert_eq!(h.returns(wb, came), vec![]);
    assert_eq!(
        versions_of(&h, wb),
        [
            version(MERGED, "It depends on no item."),
            version(WAITING, &says(OPEN, &[(a, "a", "open")])),
        ]
    );
    // It merges: the block lists it as merged, and the value is the one of a work that waits for nothing.
    h.through(wa);
    assert_eq!(
        versions_of(&h, wb).last(),
        Some(&version(MERGED, &says(ENDED, &[(a, "a", "merged")])))
    );
}

/// A flow whose agent cell watches the dependencies block and is run only while the block says every dependency has
/// merged, as the first cell of each flow is, and the merge, which waits for a verdict nobody gives: once the cell has
/// returned, the work stands at the merge with no round under way, where a round of the cell may begin.
fn watcher() -> Compiled {
    let flow = r#"
        name = "watcher"
        order = ["note", "merge"]
        [limits]
        runs = 3
        returns = 3
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/text.toml", ""),
        ("blocks/verdict.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
        ("blocks/merged.toml", "shown = true\n"),
        DEPENDENCIES_BLOCK,
        RUNNING_BLOCK,
        READY_TEST,
    ];
    let note = r#"
        title = "Note"
        kind = "agent"
        line = "main"
        task = "Note what the work depends on."
        requires = { test = "ready" }
        watches = ["deps"]
        outputs = ["text"]

        [kinds]
        deps = "latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        requires = { verdict = "yes" }
        watches = ["text", "verdict"]
        outputs = ["merged"]
    "#;
    compiled(flow, &parts, &[("note", note), ("merge", merge)])
}

/// Whether these todos begin a round of the cell `note` of the work.
fn begins_note(todos: &[Todo], work: WorkNumber) -> bool {
    (todos.iter())
        .any(|todo| todo.work == work && matches!(&todo.effect, Effect::Round { cell, .. } if cell.0 == "note"))
}

// A dependency that has ended joins the list under the value the block already has: the text changes and no cell that
// watches the block is run again. One that has not ended changes the value, and the cell is run once the work waits for
// nothing: the same work, in the same place, with only the value told apart.
#[test]
fn a_dependency_that_has_ended_is_listed_under_the_same_value_and_runs_no_cell_that_watches_the_block() {
    let mut flows = flows();
    flows.push(watcher());
    let mut h = H::with(flows);
    let (a, _) = h.add(new_item("a", &[], "plain"));
    let (x, wx) = h.add(new_item("x", &[], "watcher"));
    let (_, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled");
    h.released(todos);
    assert_eq!(rounds(&h.let_on(wx)), [(wx, "note".to_string(), 1)]);
    let kept = h.d().work(wx).expect("the work is there");
    let came = proper(kept.flow, "note");
    h.returns(wx, came);
    assert_eq!(versions_of(&h, wx), [version(MERGED, "It depends on no item.")]);
    // The work stands at the merge, waiting for the verdict, and no round is under way, so one of `note` could begin.
    assert!(
        h.d().pending().iter().all(|todo| todo.work != wx),
        "{:?}",
        h.d().pending()
    );
    let (made, todos) = h.change(x, ItemChange::DependsOn(a));
    assert!(made);
    assert!(!begins_note(&todos, wx), "{todos:?}");
    assert_eq!(
        versions_of(&h, wx),
        [
            version(MERGED, "It depends on no item."),
            version(MERGED, &says(ENDED, &[(a, "a", "cancelled")])),
        ]
    );
    // A dependency that is still open changes the value: the work waits for it, and when it ends, the value changes
    // again and the cell is run.
    let (c, wc) = h.add(new_item("c", &[], "plain"));
    let (made, todos) = h.change(x, ItemChange::DependsOn(c));
    assert!(made);
    assert!(!begins_note(&todos, wx), "{todos:?}");
    assert_eq!(
        versions_of(&h, wx).last(),
        Some(&version(
            WAITING,
            &says(OPEN, &[(a, "a", "cancelled"), (c, "c", "open")])
        ))
    );
    // The round of the cancelled work is stopped first; the work depends on it until it has ended.
    let (_, todos) = h.changes(vec![(c, Asked::Cancel)]).expect("c is cancelled");
    assert!(!begins_note(&todos, wx), "{todos:?}");
    let todos = h.stops(wc);
    assert!(begins_note(&todos, wx), "{todos:?}");
    assert_eq!(
        versions_of(&h, wx).last(),
        Some(&version(
            MERGED,
            &says(ENDED, &[(a, "a", "cancelled"), (c, "c", "cancelled")])
        ))
    );
}

#[test]
fn a_started_work_that_gives_a_dependency_up_goes_on_at_once_where_it_stands() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "short"));
    let (b, wb) = h.add(new_item("b", &[], "judged"));
    h.let_on(wb);
    let (changed, _) = h.change(b, ItemChange::DependsOn(a));
    assert!(changed);
    let kept = h.d().work(wb).expect("the work is there");
    let came = proper(kept.flow, "write");
    assert_eq!(h.returns(wb, came), vec![]);
    assert_eq!(h.decision(wb), waits_for_dependencies("judge"));
    let (changed, todos) = h.change(b, ItemChange::NoLongerDependsOn(a));
    assert!(changed);
    assert_eq!(rounds(&todos), [(wb, "judge".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
}

#[test]
fn an_item_waits_for_the_item_of_another_project_it_depends_on_as_for_one_of_its_own() {
    let mut h = H::new();
    let (a, wa) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("a", &[], "short")
    });
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    let project = |h: &H, work| h.d().work(work).expect("the work is there").item.project.clone();
    assert_eq!(project(&h, wa).as_deref(), Some("two"));
    assert_eq!(project(&h, wb).as_deref(), Some(PROJECT));
    assert_eq!(h.dependencies(wb).as_deref(), Some(WAITING));
    // Opened, it does not bring the item of another project into the running scope: that project's own opening does.
    assert_eq!(rounds(&h.let_on(wb)), []);
    assert_eq!(h.decision(wb), waits_for_dependencies("write"));
    assert_eq!(rounds(&h.let_on(wa)), [(wa, "draft".to_string(), 1)]);
    to_merge(&mut h, wa);
    assert_eq!(
        h.decision(wb),
        waits_for_dependencies("write"),
        "held back until the other merges"
    );
    let todos = h.hands_in(wa, &[("merged", None)]);
    assert_eq!(h.decision(wa), Decision::Ended(End::Merged));
    assert_eq!(rounds(&h.released(todos)), [(wb, "write".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    // Opened again, each item keeps its project.
    h.reopen();
    assert_eq!(project(&h, wa).as_deref(), Some("two"));
}

#[test]
fn a_waiting_work_not_yet_let_on_has_its_block_written_at_the_merge_and_begins_when_let_on() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    h.let_on(wa);
    let todos = h.through(wa);
    assert_eq!(todos, vec![], "a paused work was given something to do");
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    // Not started by the owner, it has nothing new to run its first cell, and waits at the merge for a new version of
    // what runs it.
    assert_eq!(h.decision(wb), waits_for_what_runs_the_merge());
    let todos = h.let_on(wb);
    assert_eq!(rounds(&todos), [(wb, "write".to_string(), 1)]);
}

#[test]
fn a_chain_of_three_starts_each_as_the_one_before_merges() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "judged"));
    let (b, wb) = h.add(new_item("b", &[a], "short"));
    let (_, wc) = h.add(new_item("c", &[b], "judged"));
    for w in [wc, wb, wa] {
        h.let_on(w);
    }
    assert_eq!(h.decision(wb), waits_for_dependencies("draft"));
    assert_eq!(h.decision(wc), waits_for_dependencies("write"));
    let todos = h.through(wa);
    assert_eq!(rounds(&todos), [(wb, "draft".to_string(), 1)]);
    assert_eq!(h.decision(wc), waits_for_dependencies("write"));
    assert_eq!(h.dependencies(wc).as_deref(), Some(WAITING));
    let todos = h.through(wb);
    assert_eq!(rounds(&todos), [(wc, "write".to_string(), 1)]);
    let todos = h.through(wc);
    assert_eq!(todos, vec![]);
}

#[test]
fn an_item_depending_on_two_starts_only_once_both_have_merged() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (b, wb) = h.add(new_item("b", &[], "plain"));
    let (_, wc) = h.add(new_item("c", &[a, b], "judged"));
    for w in [wa, wb, wc] {
        h.let_on(w);
    }
    let todos = h.through(wb);
    assert_eq!(todos, vec![]);
    assert_eq!(h.dependencies(wc).as_deref(), Some(WAITING));
    assert_eq!(h.decision(wc), waits_for_dependencies("write"));
    let todos = h.through(wa);
    assert_eq!(rounds(&todos), [(wc, "write".to_string(), 1)]);
    assert_eq!(h.dependencies(wc).as_deref(), Some(MERGED));
}

#[test]
fn a_cancelled_dependency_lets_the_item_start_once_the_round_being_stopped_has_come_back() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    h.let_on(wb);
    h.let_on(wa);
    assert_eq!(h.decision(wb), waits_for_dependencies("write"));
    let (run, ..) = h.round(wa);
    let todos = h.on(wa, Event::Cancelled { why: None });
    // The round of the cancelled work is stopped, and the work that depends on it waits: the cancelled work has not
    // ended while its round has not.
    let stop = Todo {
        work: wa,
        effect: Effect::Stop { run },
    };
    assert_eq!(todos, [stop]);
    assert_eq!(h.decision(wb), waits_for_dependencies("write"));
    assert_eq!(h.dependencies(wb).as_deref(), Some(WAITING));
    // The round has come back: the cancelled work has ended, what it held is let go, and the work that depends on it
    // begins.
    let spent = h.spent();
    let came = hands_in(&[("plan", None)]);
    let release = Todo {
        work: wa,
        effect: Effect::Release { end: End::Cancelled },
    };
    let todos = h.on(wa, Event::Returned { run, came, spent });
    let (released, begun): (Vec<Todo>, Vec<Todo>) = todos.into_iter().partition(|todo| *todo == release);
    assert_eq!(released, [release]);
    assert_eq!(rounds(&begun), [(wb, "write".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    assert_eq!(h.d().items_waited_for(wb), Vec::<ItemNumber>::new());
    // The cancel took no dependency away.
    assert_eq!(h.d().work(wb).expect("the work is there").item.depends_on, [a]);
    assert_eq!(h.on(wa, Event::Released), vec![]);
    assert_eq!(h.decision(wa), Decision::Ended(End::Cancelled));
}

#[test]
fn an_item_added_after_its_dependency_merged_says_so_from_its_first_entry_and_starts_when_let_on() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    h.let_on(wa);
    h.through(wa);
    let (_, wb) = h.add(new_item("b", &[a], "short"));
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    let kept = h.d().work(wb).expect("the work is there");
    let writes: Vec<Option<&str>> = (kept.work.records.written.iter())
        .filter(|w| w.block == block("deps"))
        .map(|w| w.value.as_deref())
        .collect();
    assert_eq!(writes, [Some(MERGED)], "the block was written otherwise");
    let todos = h.let_on(wb);
    assert_eq!(rounds(&todos), [(wb, "draft".to_string(), 1)]);
}

/// Two items, the second depending on the first and let on; the first's merge round under way, its end to be told to
/// a driver whose store fails as the plan says.
fn merging(plan: Plan) -> (H, WorkNumber, WorkNumber, Outcome<Vec<Todo>>) {
    merging_with(plan, false)
}

/// As [`merging`], every item closed by the owner as the merge's round is under way where `closed` says so: the merge
/// goes on to its end, opening the driver writes no work's block of whether it runs then, and the records of the work
/// say the same history whether or not the opening failed.
fn merging_with(plan: Plan, closed: bool) -> (H, WorkNumber, WorkNumber, Outcome<Vec<Todo>>) {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    h.let_on(wb);
    to_merge(&mut h, wa);
    if closed {
        h.close_all();
    }
    let (run, ..) = h.round(wa);
    h.arm(plan);
    let now = h.now();
    let spent = h.spent();
    let came = hands_in(&[("merged", None)]);
    let outcome = h.try_on(now, wa, Event::Returned { run, came, spent });
    (h, wa, wb, outcome)
}

#[test]
fn opened_after_a_failure_between_the_merge_being_kept_and_the_dependents_block_the_block_is_brought_to_agree() {
    let plan = Plan::Fail {
        op: Some(Op::Save),
        n: 2,
        on: false,
    };
    let (mut h, wa, wb, outcome) = merging(plan);
    assert!(h.failed(), "the second save never came");
    assert!(
        matches!(outcome, Outcome::Stopped { kept: true }),
        "the merge was not said to be kept"
    );
    let todos = h.restart();
    assert_eq!(h.decision(wa), Decision::Ended(End::Merged));
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    assert_eq!(rounds(&h.released(todos)), [(wb, "write".to_string(), 1)]);
}

#[test]
fn opened_after_a_stop_right_after_the_merge_was_kept_the_block_is_brought_to_agree() {
    let (mut h, wa, wb, outcome) = merging(Plan::DieAfter { n: 1 });
    assert!(h.dead());
    assert!(
        matches!(outcome, Outcome::Stopped { kept: true }),
        "the merge was not said to be kept"
    );
    let todos = h.restart();
    assert_eq!(h.decision(wa), Decision::Ended(End::Merged));
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    assert_eq!(rounds(&h.released(todos)), [(wb, "write".to_string(), 1)]);
}

#[test]
fn a_failure_of_the_merge_itself_keeps_nothing_and_it_is_told_again() {
    let plan = Plan::Fail {
        op: Some(Op::Save),
        n: 1,
        on: false,
    };
    let (mut h, wa, wb, outcome) = merging(plan);
    assert!(
        matches!(outcome, Outcome::Stopped { kept: false }),
        "the failed merge was said to be kept"
    );
    let todos = h.restart();
    assert_eq!(rounds(&todos), [(wa, "merge".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(WAITING));
    let todos = h.hands_in(wa, &[("merged", None)]);
    assert_eq!(rounds(&h.released(todos)), [(wb, "write".to_string(), 1)]);
}

/// Every version of the work's dependencies block: its value and its text.
fn versions_of(h: &H, work: WorkNumber) -> Vec<(Option<String>, String)> {
    let kept = h.d().work(work).expect("the work is there");
    let versions = decide::versions(&kept.work.records);
    (versions.get(&block("deps")).into_iter().flatten())
        .map(|v| {
            let text = kept
                .work
                .contents
                .get(&(block("deps"), v.at))
                .map(|c| c.read().expect("the text is held").to_string())
                .unwrap_or_default();
            (v.value.clone(), text)
        })
        .collect()
}

fn version(value: &str, text: &str) -> (Option<String>, String) {
    (Some(value.to_string()), text.to_string())
}

/// The first line of the test flow's block while an item it depends on is open, and once none is.
const OPEN: &str = "Waits for the items below that are open.";
const ENDED: &str = "Every item this one depends on has merged.";

/// What the test flow's block says: its first line, then one line for each dependency, as the block's `writes` word
/// them.
fn says(first: &str, dependencies: &[(ItemNumber, &str, &str)]) -> String {
    let mut text = first.to_string();
    for (item, title, state) in dependencies {
        text.push_str(&format!("\n{item} \"{title}\": {state}"));
    }
    text
}

#[test]
fn the_blocks_text_says_which_items_are_still_waited_for_and_a_cancelled_one_is_not_among_them() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    let (b, wb) = h.add(new_item("b", &[], "short"));
    let (_, wc) = h.add(new_item("c", &[a, b], "judged"));
    h.let_on(wc);
    h.let_on(wa);
    h.let_on(wb);
    // One of the two merges: the block still says waiting, now for the other alone, and the work does not start.
    let todos = h.through(wa);
    assert_eq!(todos, vec![]);
    assert_eq!(h.decision(wc), waits_for_dependencies("write"));
    assert_eq!(h.d().items_waited_for(wc), [b]);
    // The other is cancelled: the block says it waits for nothing, and the work starts, once the round of the cancelled
    // work has stopped and it has ended.
    let (run, ..) = h.round(wb);
    let todos = h.on(wb, Event::Cancelled { why: None });
    let stop = Todo {
        work: wb,
        effect: Effect::Stop { run },
    };
    assert_eq!(todos, [stop]);
    assert_eq!(h.decision(wc), waits_for_dependencies("write"));
    let release = Todo {
        work: wb,
        effect: Effect::Release { end: End::Cancelled },
    };
    let todos = h.stops(wb);
    let (_, begun): (Vec<Todo>, Vec<Todo>) = todos.into_iter().partition(|todo| *todo == release);
    assert_eq!(rounds(&begun), [(wc, "write".to_string(), 1)]);
    assert_eq!(
        versions_of(&h, wc),
        [
            version(WAITING, &says(OPEN, &[(a, "a", "open"), (b, "b", "open")])),
            version(WAITING, &says(OPEN, &[(a, "a", "merged"), (b, "b", "open")])),
            version(MERGED, &says(ENDED, &[(a, "a", "merged"), (b, "b", "cancelled")])),
        ]
    );
    assert_eq!(h.d().items_waited_for(wc), Vec::<ItemNumber>::new());
    // Opening again writes nothing more: the block says what it stands for.
    h.reopen();
    assert_eq!(versions_of(&h, wc).len(), 3);
}

#[test]
fn a_cancelled_dependency_is_waited_for_no_more_beside_one_still_going() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    let (b, wb) = h.add(new_item("b", &[], "short"));
    let (_, wc) = h.add(new_item("c", &[b, a], "short"));
    h.on(wa, Event::Cancelled { why: None });
    assert_eq!(
        versions_of(&h, wc),
        [
            version(WAITING, &says(OPEN, &[(a, "a", "open"), (b, "b", "open")])),
            version(WAITING, &says(OPEN, &[(a, "a", "cancelled"), (b, "b", "open")])),
        ]
    );
    // Opened, it brings the one still going into the running scope, which begins.
    assert_eq!(rounds(&h.let_on(wc)), [(wb, "draft".to_string(), 1)]);
    assert_eq!(h.decision(wc), waits_for_dependencies("draft"));
    // Only the one still going is waited for.
    assert_eq!(h.d().items_waited_for(wc), [b]);
}

#[test]
fn an_item_added_on_a_cancelled_item_waits_for_nothing_and_starts_when_let_on() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "plain"));
    h.on(wa, Event::Cancelled { why: None });
    let (_, wb) = h.add(new_item("b", &[a], "short"));
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    assert_eq!(h.d().work(wb).expect("the work is there").item.depends_on, [a]);
    let todos = h.let_on(wb);
    assert_eq!(rounds(&todos), [(wb, "draft".to_string(), 1)]);
}

#[test]
fn a_work_whose_flow_has_no_dependencies_block_waits_for_no_item() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "judged"));
    let (_, wb) = h.add(new_item("b", &[a], "plain"));
    // Opened, it brings the item it depends on into the running scope: both begin at once.
    let todos = h.let_on(wb);
    assert_eq!(
        rounds(&todos),
        [(wa, "write".to_string(), 1), (wb, "write".to_string(), 1)]
    );
}

#[test]
fn a_block_left_to_bring_to_agree_on_a_store_that_fails_as_it_is_written_stops_the_opening() {
    let plan = Plan::Fail {
        op: Some(Op::Save),
        n: 2,
        on: false,
    };
    let (mut h, _, wb, outcome) = merging_with(plan, true);
    assert!(matches!(outcome, Outcome::Stopped { kept: true }));
    // Every item was closed by the owner, so the driver writes no work's block of whether it runs as it opens: the
    // first save is the write of the block, and it fails.
    let now = Time(h.clock);
    let failing = Plan::Fail {
        op: Some(Op::Save),
        n: 1,
        on: false,
    };
    let (opened, calls) = open_with_plan(&h.db, failing, now);
    assert!(
        calls.lock().expect("the calls are noted").failed,
        "the opening made no save"
    );
    assert_eq!(opened.err(), Some(Fault::Store(failure())));
    // The work holds its dependencies block as it was added, and no more.
    let kept = h.reader.load(wb).expect("the work loads");
    assert_eq!(
        (kept.records.written.iter())
            .filter(|w| w.block == block("deps"))
            .count(),
        1,
        "a failed write was kept"
    );
    // Opened on a store that works, it ends as the same history with no failure: each entry added at the same time, the
    // moments that the stop put apart aside.
    h.restart();
    let (straight, _, _, outcome) = merging_with(Plan::Never, true);
    assert!(matches!(outcome, Outcome::Done(_)));
    h.check();
    straight.check();
    let by_time_alone = |mut state: State| {
        state.works = (state.works.into_iter())
            .map(|(head, work)| (head, by_time(&work)))
            .collect();
        state.file.remove("moments");
        // Each opening is a launch of its own, and the opening that failed ended its launch as a fault.
        state.file.remove("launches");
        state.file.remove("launch_flows");
        state.file.remove("launch_ends");
        state
    };
    assert_eq!(
        by_time_alone(h.state()),
        by_time_alone(straight.state()),
        "opened after the failure, the driver holds otherwise"
    );
}

#[test]
fn a_store_that_fails_at_the_second_dependents_write_keeps_the_merge_and_opening_brings_both_to_agree() {
    let mut h = H::new();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    let (_, wc) = h.add(new_item("c", &[a], "short"));
    h.let_on(wb);
    h.let_on(wc);
    h.let_on(wa);
    to_merge(&mut h, wa);
    let (run, ..) = h.round(wa);
    // The first save keeps the merge, the second the first dependent's block, the third fails.
    h.arm(Plan::Fail {
        op: Some(Op::Save),
        n: 3,
        on: false,
    });
    let now = h.now();
    let spent = h.spent();
    let came = hands_in(&[("merged", None)]);
    let outcome = h.try_on(now, wa, Event::Returned { run, came, spent });
    assert!(h.failed(), "the third save never came");
    assert!(
        matches!(outcome, Outcome::Stopped { kept: true }),
        "the merge was not said to be kept"
    );
    // A dependent is written given no slot, the free slots going out once every dependent is written: the first
    // dependent's write was kept, and no round of either began.
    assert_eq!(h.reader.load(wb).expect("the work loads").records.started.len(), 0);
    assert_eq!(h.reader.load(wc).expect("the work loads").records.started.len(), 0);
    let todos = h.restart();
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
    assert_eq!(h.dependencies(wc).as_deref(), Some(MERGED));
    // Opened again, the driver writes the second dependent's block, and gives the free slots in its order.
    assert_eq!(
        rounds(&h.released(todos)),
        [(wb, "write".to_string(), 1), (wc, "draft".to_string(), 1)]
    );
}

#[test]
fn a_person_may_not_write_the_dependencies_block_and_the_outside_may_as_things_stand() {
    let mut h = H::new();
    let (a, _) = h.add(new_item("a", &[], "short"));
    let (_, wb) = h.add(new_item("b", &[a], "judged"));
    h.let_on(wb);
    let why = h.refused(|d, now| {
        d.happened(now, wb, wrote("deps", Outsider::Person, Some(MERGED)))
            .map(drop)
    });
    assert_eq!(
        refusal(why),
        engine::Refused::NotTheirs {
            block: block("deps"),
            by: Outsider::Person,
        }
    );
    // A hole, stated as it is: a write by the outside does not say which source it is from, so the engine's loop
    // takes the outside's write of the block the driver alone is to write, and the work starts though the item it
    // depends on has not merged. This test is to change when the loop refuses that write.
    let now = h.now();
    let written = h.dm().happened(now, wb, wrote("deps", Outsider::Outside, Some(MERGED)));
    let todos = written.expect("the outside's write is taken");
    assert_eq!(rounds(&todos), [(wb, "write".to_string(), 1)]);
    assert_eq!(h.dependencies(wb).as_deref(), Some(MERGED));
}
