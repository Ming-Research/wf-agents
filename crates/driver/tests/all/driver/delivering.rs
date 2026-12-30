//! Deliverable items: an item on the deliver flow as the repository defines it (`flow/deliver`), which has nothing to
//! do of its own and is made of the items it depends on. Its one cell waits until each has ended,
//! runs once, and the work has then ended as merged, so that an item that depends on it may start in its turn. The
//! driver knows no flow by its name: the deliver flow is one more definition with a dependencies block. What the item
//! is to deliver is its background, which people write and no cell reads.

use std::path::Path;

use driver::{Asked, DEPENDENCIES, READY};
use flow::{Compiled, Has};

use super::*;

/// The engineer's flow as the repository defines it (`flow/engineer`), compiled against what the engine has for it.
pub(super) fn engineer() -> Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer");
    let source = flow::read(&dir).expect("the engineer's flow is read");
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let has = Has {
        sources: names(&[
            "completion_hold",
            "reach_declaration",
            "answer",
            "asked",
            "handed_in",
            "conversation",
            "words",
            DEPENDENCIES,
            "main",
            "start",
            "running",
            "head",
            "test_times",
            "expected_files",
            "protected_reasons",
            "ahead",
            "precheck",
            "lot",
            "merge_mode",
            "batch_return",
            "merge_first",
            "fork_runs",
            "test_runs",
            "tree",
        ]),
        acts: names(&[
            "start",
            "check",
            "mergeable",
            "enter",
            "reach",
            "ahead",
            "precheck",
            "landable",
            "merge",
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
        ]),
        // The tools the flow names for its agent cells, the fields of a return its data are written through, and the
        // place the engine fills with what changed of the tree.
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the engineer's flow compiles")
}

/// The key the first cell of the deliver flow and of the engineer's waits on: the items the item depends on merged.
fn ready() -> decide::Condition {
    decide::Condition::Is {
        block: DEPENDENCIES.into(),
        value: READY.to_string(),
    }
}

/// The driver with the flows of the tests, the deliver flow and the engineer's.
fn harness() -> H {
    let mut flows = flows();
    flows.extend([deliver(), engineer()]);
    H::with(flows)
}

/// The deliverable waits at its one cell for the items it is made of to have ended.
fn waits_to_be_delivered() -> Decision {
    Decision::Wait {
        at: "V1".into(),
        on: vec![Waited::Precondition {
            on: ready(),
            by: vec![dependencies()],
        }],
    }
}

/// The owner puts the item on hold, which the driver must take: it begins nothing though the deliverable that is made
/// of it runs.
fn hold(h: &mut H, item: ItemNumber) {
    assert!(h.change(item, store::ItemChange::Hold(Some("Not yet.".to_string()))).0);
}

/// How many runs of the work started.
fn runs(h: &H, work: WorkNumber) -> usize {
    h.d().work(work).expect("the work is there").work.records.started.len()
}

#[test]
fn a_deliverable_waits_while_an_item_it_is_made_of_has_not_merged_and_is_delivered_once_all_have() {
    let mut h = harness();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (b, wb) = h.add(new_item("b", &[], "plain"));
    let (_, wd) = h.add(new_item("d", &[a, b], "deliver"));
    // Opened, it brings the items it is made of into the running scope, which begin.
    assert_eq!(
        rounds(&h.let_on(wd)),
        [(wa, "draft".to_string(), 1), (wb, "write".to_string(), 1)]
    );
    assert_eq!(h.decision(wd), waits_to_be_delivered());
    // The block says which items it waits for, one line each with its title, each number written as an item's number
    // is: with a `#`.
    let kept = h.d().work(wd).expect("the work is there");
    let text = dependencies_text(kept.flow, kept.work).expect("the block says what it waits for");
    assert_eq!(
        text,
        format!("The work waits until the items below that are open have ended.\n{a} \"a\": open\n{b} \"b\": open")
    );
    assert!(text.contains("#3 \"a\": open\n#5 \"b\": open"), "{text}");
    // One of the two merges: the deliverable still waits.
    let todos = h.through(wa);
    assert_eq!(todos, vec![]);
    assert_eq!(h.decision(wd), waits_to_be_delivered());
    assert_eq!(runs(&h, wd), 0);
    // The other merges: its cell runs in that very call, once, and the work has ended.
    let todos = h.through(wb);
    assert_eq!(rounds(&todos), [(wd, "V1".to_string(), 1)]);
    let todos = h.hands_in(wd, &[("delivered", None)]);
    assert_eq!(h.released(todos), vec![]);
    assert_eq!(h.decision(wd), Decision::Ended(End::Merged));
    assert_eq!(runs(&h, wd), 1);
    assert_eq!(h.on(wd, Event::Look), vec![]);
}

#[test]
fn a_deliverable_made_of_no_item_is_delivered_as_soon_as_it_is_let_on() {
    let mut h = harness();
    let (_, wd) = h.add(new_item("d", &[], "deliver"));
    // It waits for nothing but its item to come into the running scope.
    assert_eq!(h.dependencies(wd).as_deref(), Some(READY));
    assert!(
        matches!(h.decision(wd), Decision::Stopped { ref value, .. } if value == driver::OUT),
        "{:?}",
        h.decision(wd)
    );
    let todos = h.let_on(wd);
    assert_eq!(rounds(&todos), [(wd, "V1".to_string(), 1)]);
    h.hands_in(wd, &[("delivered", None)]);
    assert_eq!(h.decision(wd), Decision::Ended(End::Merged));
    assert_eq!(runs(&h, wd), 1);
}

#[test]
fn an_engineers_item_that_depends_on_a_deliverable_starts_only_once_the_deliverable_has_ended() {
    let mut h = harness();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (d, wd) = h.add(new_item("d", &[a], "deliver"));
    let (_, we) = h.add(new_item("e", &[d], "engineer"));
    for work in [we, wd, wa] {
        h.let_on(work);
    }
    let waits_to_start = Decision::Wait {
        at: "S1".into(),
        on: vec![Waited::Precondition {
            on: ready(),
            // The engineer's item waits for the items it depends on to end, not for the owner.
            by: vec![dependencies()],
        }],
    };
    assert_eq!(h.decision(we), waits_to_start);
    // The item the deliverable is made of merges: the deliverable runs, and the engineer's item still waits.
    let todos = h.through(wa);
    assert_eq!(rounds(&todos), [(wd, "V1".to_string(), 1)]);
    assert_eq!(h.decision(we), waits_to_start);
    // The deliverable ends: the engineer's item starts in that very call.
    let todos = h.hands_in(wd, &[("delivered", None)]);
    assert_eq!(h.decision(wd), Decision::Ended(End::Merged));
    assert_eq!(rounds(&h.released(todos)), [(we, "S1".to_string(), 1)]);
}

#[test]
fn a_deliverable_is_delivered_once_what_it_is_made_of_has_merged_past_an_item_that_was_cancelled() {
    let mut h = harness();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let (b, _) = h.add(new_item("b", &[], "plain"));
    hold(&mut h, b);
    let (_, wd) = h.add(new_item("d", &[a, b], "deliver"));
    h.let_on(wd);
    // b is cancelled: the deliverable still waits, for a alone.
    let (_, todos) = h.changes(vec![(b, Asked::Cancel)]).expect("b is cancelled");
    h.released(todos);
    assert_eq!(h.decision(wd), waits_to_be_delivered());
    assert_eq!(h.d().items_waited_for(wd), [a]);
    // a merges: the deliverable runs in that very call, keeps b among what it is made of, and has ended.
    let todos = h.through(wa);
    assert_eq!(rounds(&todos), [(wd, "V1".to_string(), 1)]);
    h.hands_in(wd, &[("delivered", None)]);
    assert_eq!(h.decision(wd), Decision::Ended(End::Merged));
    assert_eq!(h.d().work(wd).expect("the work is there").item.depends_on, [a, b]);
}

#[test]
fn a_deliverable_all_of_whose_items_were_cancelled_is_delivered_as_the_last_is_cancelled() {
    let mut h = harness();
    let (a, _) = h.add(new_item("a", &[], "short"));
    let (b, _) = h.add(new_item("b", &[], "plain"));
    for item in [a, b] {
        hold(&mut h, item);
    }
    let (_, wd) = h.add(new_item("d", &[a, b], "deliver"));
    h.let_on(wd);
    let (_, todos) = h.changes(vec![(a, Asked::Cancel)]).expect("a is cancelled");
    h.released(todos);
    assert_eq!(h.decision(wd), waits_to_be_delivered());
    // A dependency on a cancelled item holds as one on a merged item does: the deliverable runs as the last goes.
    let (_, todos) = h.changes(vec![(b, Asked::Cancel)]).expect("b is cancelled");
    let todos = h.released(todos);
    assert_eq!(rounds(&todos), [(wd, "V1".to_string(), 1)]);
    h.hands_in(wd, &[("delivered", None)]);
    assert_eq!(h.decision(wd), Decision::Ended(End::Merged));
    assert_eq!(runs(&h, wd), 1);
}

/// A flow of one engine cell that ends the work as completed without changes.
fn completion() -> Compiled {
    let acts = flow::act_file("start");
    compiled(
        r#"
        name = "completion"
        order = ["finish"]
        [limits]
        runs = 1
        returns = 1
        calls = 1
        leaves = 1
        "#,
        &[
            (acts.as_str(), "ends_work = \"completed\""),
            START_BLOCK,
            ("blocks/completed.toml", "shown = true"),
        ],
        &[(
            "finish",
            r#"
            title = "Complete"
            kind = "engine"
            act = "start"
            watches = ["start"]
            outputs = ["completed"]
        "#,
        )],
    )
}

#[test]
fn a_deliverable_can_use_a_completed_dependency_and_find_its_conclusion() {
    let completed = completion();
    let mut h = H::with(vec![deliver(), completed]);
    let (item, work) = h.add(new_item("Ruling on existing evidence", &[], "completion"));
    let (_, dependent) = h.add(new_item("Use the conclusion", &[item], "deliver"));
    h.let_on(dependent);
    assert_eq!(h.decision(dependent), waits_to_be_delivered());
    let todos = h.hands_in(work, &[("completed", None)]);
    let todos = h.released(todos);
    assert_eq!(h.decision(work), Decision::Ended(End::Completed));
    assert_eq!(rounds(&todos), [(dependent, "V1".to_string(), 1)]);
    let kept = h.d().work(dependent).expect("the dependent");
    let text = dependencies_text(kept.flow, kept.work).expect("the dependency result was kept");
    assert_eq!(
        text,
        format!(
            "Every item this one depends on has ended.\n{item} \"Ruling on existing evidence\": completed without \
             changes; its work record holds the conclusion and evidence"
        )
    );
}

#[test]
fn a_deliverables_block_says_how_each_item_it_is_made_of_stands_with_its_title() {
    let mut flows = flows();
    flows.extend([deliver(), completion()]);
    let mut h = H::with(flows);
    let (merged, wm) = h.add(new_item("Merged one", &[], "short"));
    let (cancelled, _) = h.add(new_item("Cancelled one", &[], "plain"));
    let (open, _) = h.add(new_item("Open one", &[], "plain"));
    let (completed, wc) = h.add(new_item("Completed one", &[], "completion"));
    let (_, wd) = h.add(new_item("d", &[merged, cancelled, open, completed], "deliver"));
    hold(&mut h, cancelled);
    hold(&mut h, open);
    h.let_on(wd);
    h.through(wm);
    let todos = h.hands_in(wc, &[("completed", None)]);
    h.released(todos);
    let (_, todos) = h
        .changes(vec![(cancelled, Asked::Cancel)])
        .expect("cancelled is cancelled");
    h.released(todos);
    let said = |h: &H| {
        let kept = h.d().work(wd).expect("the deliverable");
        dependencies_text(kept.flow, kept.work).expect("the block says how each dependency stands")
    };
    let lines = format!(
        "{merged} \"Merged one\": merged\n{cancelled} \"Cancelled one\": cancelled\n{open} \"Open one\": open\n\
         {completed} \"Completed one\": completed without changes; its work record holds the conclusion and evidence"
    );
    assert_eq!(
        said(&h),
        format!("The work waits until the items below that are open have ended.\n{lines}")
    );
    // The last item ends: the block says every one has, and how.
    let (_, todos) = h.changes(vec![(open, Asked::Cancel)]).expect("open is cancelled");
    h.released(todos);
    assert_eq!(
        said(&h),
        format!(
            "Every item this one depends on has ended.\n{}",
            lines.replace("\"Open one\": open", "\"Open one\": cancelled")
        )
    );
}

fn completion_ending(proof: &str) -> Compiled {
    let act = flow::act_file("start");
    let block = format!("blocks/{proof}.toml");
    let cell = format!(
        r#"
            title = "Complete"
            kind = "engine"
            act = "start"
            watches = ["start"]
            outputs = ["conclusion", "{proof}"]
        "#
    );
    compiled(
        "name = \"completion\"\norder = [\"finish\"]\n[limits]\nruns = 1\nreturns = 1\ncalls = 1\nleaves = 1\n",
        &[
            (act.as_str(), "ends_work = \"completed\""),
            START_BLOCK,
            ("blocks/conclusion.toml", "shown = true"),
            (&block, "shown = true"),
        ],
        &[("finish", &cell)],
    )
}

#[test]
fn a_release_after_an_upgrade_uses_the_proof_output_declared_by_the_recorded_ending() {
    let mut h = H::with(vec![completion_ending("old_snapshot")]);
    let (_, work) = h.add_let_on(new_item("Review the evidence", &[], "completion"));
    h.hands_in(work, &[("conclusion", None), ("old_snapshot", None)]);
    let todos = h.install(vec![completion_ending("fresh_snapshot")]);
    let kept = h.d().work(work).expect("the completed work is kept");
    assert!(!kept.on.installed());
    assert_eq!(kept.decision(), Decision::Ended(End::Completed));
    assert_eq!(
        kept.completion_proof(),
        Some(("old_snapshot".into(), kept.work.records.finished.last().unwrap().at))
    );
    assert_eq!(
        todos
            .iter()
            .filter(|todo| matches!(todo.effect, Effect::Release { .. }) && todo.work == work)
            .count(),
        1
    );
    h.released(todos);
    assert!(
        !h.restart()
            .iter()
            .any(|todo| matches!(todo.effect, Effect::Release { .. }) && todo.work == work)
    );
    assert_eq!(runs(&h, work), 1);
}

#[test]
fn a_completion_round_resumed_across_an_upgrade_releases_with_the_proof_it_actually_wrote() {
    let mut h = H::with(vec![completion_ending("old_snapshot")]);
    let (_, work) = h.add_let_on(new_item("Review the evidence", &[], "completion"));
    let began = h.d().work(work).unwrap().work.records.started.last().unwrap().at;
    let todos = h.install(vec![completion_ending("fresh_snapshot")]);
    assert_eq!(rounds(&todos), [(work, "finish".into(), 1)]);
    let todos = h.hands_in(work, &[("conclusion", None), ("fresh_snapshot", None)]);
    let kept = h.d().work(work).expect("the completed work is kept");
    assert_eq!(kept.work.records.started.last().unwrap().at, began);
    assert_eq!(kept.decision(), Decision::Ended(End::Completed));
    assert_eq!(
        kept.completion_proof(),
        Some(("fresh_snapshot".into(), kept.work.records.finished.last().unwrap().at))
    );
    assert_eq!(
        todos
            .iter()
            .filter(|todo| matches!(todo.effect, Effect::Release { .. }))
            .count(),
        1
    );
}

#[test]
fn a_deliverable_added_with_its_background_keeps_it_and_is_delivered_as_one_without() {
    let mut h = harness();
    let (a, wa) = h.add(new_item("a", &[], "short"));
    let mut new = new_item("d", &[a], "deliver");
    new.writes = vec![first_write("background", None)];
    let (_, wd) = h.add(new);
    h.let_on(wd);
    assert_eq!(h.decision(wd), waits_to_be_delivered());
    // An edit of what it is to deliver runs nothing: no cell reads it.
    let todos = h.on(wd, wrote("background", Outsider::Person, None));
    assert_eq!(todos, vec![]);
    assert_eq!(h.decision(wd), waits_to_be_delivered());
    h.let_on(wa);
    let todos = h.through(wa);
    assert_eq!(rounds(&todos), [(wd, "V1".to_string(), 1)]);
    h.hands_in(wd, &[("delivered", None)]);
    assert_eq!(h.decision(wd), Decision::Ended(End::Merged));
    assert_eq!(runs(&h, wd), 1);
    let kept = h.d().work(wd).expect("the work is there");
    let background: Vec<String> = (kept.work.records.written.iter())
        .filter(|w| w.block == block("background"))
        .map(|w| {
            kept.work.contents[&(w.block.clone(), w.at)]
                .read()
                .expect("the text is held")
                .to_string()
        })
        .collect();
    assert_eq!(
        background,
        ["background, as first written", "background, as written by Person"]
    );
}
