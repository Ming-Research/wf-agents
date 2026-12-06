//! What happened in a project, told to its architect ([`driver::watched`]): each call of the driver that keeps
//! something adds to the record of what happened of the project's root one entry for each thing its architect watches
//! that came to be, in the same scope of the store as what caused it, and none for what the architect did itself;
//! opening the driver again adds none.

use driver::{Asked, NewItem};
use store::Storage;
use work::{Actor, Question, Way, Work};

use super::entries::{entries, keeper, root};
use super::*;

/// The flow of an item that a writer, which may ask the owner, does and the merge ends: the writer's questions are a
/// datum of its own, made from the file every flow of the repository takes them from, and it asks how its work is to be
/// split in the question named `split`.
fn asking() -> flow::Compiled {
    let flow = r#"
        name = "asking"
        order = ["write", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/text.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        START_BLOCK,
        (
            "../data/of_a_cell/questions.toml",
            include_str!("../../../../../flow/data/of_a_cell/questions.toml"),
        ),
        (
            "../data/of_a_cell/words.toml",
            include_str!("../../../../../flow/data/of_a_cell/words.toml"),
        ),
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Write the text."
        watches = ["start", "write_questions", "write_words"]
        outputs = ["text", "write_questions", "write_words"]
        split_question = "split"

        [kinds]
        start = "last_and_latest"
        write_questions = "all"
        write_words = "all"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["text"]
        outputs = ["merged"]
    "#;
    compiled(flow, &parts, &[("write", write), ("merge", merge)])
}

/// A harness with the flows of these tests, the project having this many slots.
fn harness(slots: usize) -> H {
    H::with_slots(vec![keeper(), plain(), asking()], slots)
}

/// The architect of the project, the work of its root: added by the owner, paused, and kept so.
fn architect(h: &mut H) -> (ItemNumber, WorkNumber, Actor) {
    let (item, work) = h.add(root(PROJECT));
    let actor = Actor::Architect {
        project: PROJECT.to_string(),
        work: work.0,
        run: RunId(1),
        call: HaltId(1),
    };
    (item, work, actor)
}

/// An item of the project on the flow, standing under its root.
fn under(root: ItemNumber, title: &str, flow: &str) -> NewItem {
    NewItem {
        under: vec![root],
        ..new_item(title, &[], flow)
    }
}

/// What the record of what happened of the work says, each entry in order.
fn told(h: &H, work: WorkNumber) -> Vec<String> {
    entries(h, work, "happened")
}

/// The words of an entry, as the repository's file of the record (`flow/data/happened.toml`) gives them.
fn ended(item: ItemNumber, title: &str, cell: &str) -> String {
    format!("{item} \"{title}\" ended: its cell {cell} finished.")
}

fn cancelled(item: ItemNumber, title: &str, who: &str, why: &str) -> String {
    format!("{item} \"{title}\" was cancelled by {who}. Why: {why}")
}

/// A question the cell asks, which it waits for or not.
fn question(name: &str, waits: bool) -> Question {
    Question::Asked {
        name: name.to_string(),
        waits,
        recommends: Some(1),
        ask: format!("Which way for {name}?"),
        options: vec![
            Way {
                does: "one way".to_string(),
                follows: "less to do".to_string(),
            },
            Way {
                does: "the other way".to_string(),
                follows: "more to do".to_string(),
            },
        ],
        about: None,
        reasons: Default::default(),
    }
}

// The engine merges a work of the project: the root of the project is told once, naming the item and the cell that
// ended its work, and the root of another project, and the item's own work, are told nothing. What the architect did
// itself, adding the item and letting it on, is told nothing either. Fails where the merge is not told, told twice, or
// told to another project.
#[test]
fn an_engine_merge_tells_the_projects_architect_once_and_no_other_project() {
    let mut h = harness(SLOTS);
    let (top, ours, by) = architect(&mut h);
    let (_, theirs) = h.add(root("two"));
    let (a, wa) = h.add_by(under(top, "a", "plain"), &by);
    h.on_by(wa, Event::Resumed, &by);
    assert_eq!(told(&h, ours), Vec::<String>::new(), "the architect's own acts");
    h.through(wa);
    assert_eq!(told(&h, ours), [ended(a, "a", "Merge")]);
    assert_eq!(told(&h, theirs), Vec::<String>::new());
}

// The owner cancels an item of the project: the architect is told once who cancelled it and the first words of why.
// Fails where the cancel is not told, or not as the owner's with the reason.
#[test]
fn the_owners_cancel_tells_the_architect_who_cancelled_and_why() {
    let mut h = harness(SLOTS);
    let (top, ours, by) = architect(&mut h);
    let (a, _) = h.add_by(under(top, "a", "plain"), &by);
    h.changes_by(vec![(a, Asked::Cancel)], "It is not needed now.", &Actor::Owner);
    assert_eq!(
        told(&h, ours),
        [cancelled(a, "a", "the owner", "It is not needed now.")]
    );
}

// The architect cancels an item of its own project: it is told nothing of it, then or at a later call of another,
// which works out what it watches from the cancel on. Fails where the architect is told of its own act.
#[test]
fn the_architects_own_cancel_tells_it_nothing() {
    let mut h = harness(SLOTS);
    let (top, ours, by) = architect(&mut h);
    let (a, _) = h.add_by(under(top, "a", "plain"), &by);
    h.changes_by(vec![(a, Asked::Cancel)], "It is not needed now.", &by);
    assert_eq!(told(&h, ours), Vec::<String>::new());
    h.outside("main", "Main is at 2.");
    assert_eq!(told(&h, ours), Vec::<String>::new(), "a later call tells it nothing");
}

// An item paused to wait for another, which the owner then cancels: the architect is told of the cancel and that the
// pause is over, naming what it waited for, each once. Fails where the pause over is not told, or told again at a
// later call.
#[test]
fn a_pause_over_tells_the_architect_once() {
    let mut h = harness(SLOTS);
    let (top, ours, by) = architect(&mut h);
    let (b, _) = h.add_by(under(top, "b", "plain"), &by);
    let waiting = NewItem {
        waits_for: vec![b],
        why: Some("It waits for b.".to_string()),
        ..under(top, "c", "plain")
    };
    let (c, _) = h.add_by(waiting, &by);
    h.changes_by(vec![(b, Asked::Cancel)], "Done another way.", &Actor::Owner);
    let over = format!("Every item the pause of {c} \"c\" waited for has merged or was cancelled: {b} \"b\".");
    let wanted = [cancelled(b, "b", "the owner", "Done another way."), over];
    assert_eq!(told(&h, ours), wanted);
    h.outside("main", "Main is at 2.");
    assert_eq!(told(&h, ours), wanted, "told once");
}

// A writer asks the owner a question, and asks how its work is to be split in the question its cell names: each is
// one entry, the second of the kind that asks how to split, naming the cell, the question and its version. Fails
// where a question is not told, or the split question is told as any other.
#[test]
fn a_question_asked_tells_the_architect_and_the_split_question_says_so() {
    let mut h = harness(SLOTS);
    let (top, ours, by) = architect(&mut h);
    let (a, wa) = h.add_by(under(top, "a", "asking"), &by);
    h.on_by(wa, Event::Resumed, &by);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", false), question("split", true)];
    h.returns(wa, came);
    assert_eq!(
        told(&h, ours),
        [
            format!("write of {a} \"a\" asked the owner the question scope, version 1."),
            format!("write of {a} \"a\" asked how to split its work, in the question split, version 2."),
        ]
    );
}

// With one slot, taken by a work's round, and an item that could start: the architect is told once the slot comes
// free, as the round's cell hands on to the merge, which takes none, and then that the work merged. Fails where the
// slot come free is not told, or told again while it stays free.
#[test]
fn a_slot_come_free_while_an_item_could_start_tells_the_architect() {
    let mut h = harness(1);
    let (top, ours, by) = architect(&mut h);
    let (a, wa) = h.add_by(under(top, "a", "plain"), &by);
    h.on_by(wa, Event::Resumed, &by);
    let (b, _) = h.add_by(under(top, "b", "plain"), &by);
    assert_eq!(told(&h, ours), Vec::<String>::new(), "the slot is taken");
    h.through(wa);
    let free = format!("A slot of the project came free while 1 of its items could start, the first {b} \"b\".");
    assert_eq!(told(&h, ours), [free, ended(a, "a", "Merge")]);
}

// A stop between what a call keeps and the entries it causes keeps neither: the owner's cancel is written, and the
// store fails at every save after it, or the process stops right after it, whose later calls all fail. The driver says
// it kept nothing, and the store holds neither the cancel nor its entry; opened again, it tells the architect nothing,
// and the cancel asked again is told once. Fails where the cancel is kept without its entry, or the driver says
// otherwise of what it kept.
#[test]
fn a_stop_between_the_cause_and_its_entries_keeps_neither() {
    let cuts = [
        (
            Plan::Fail {
                op: Some(Op::Save),
                n: 1,
                on: true,
            },
            vec![Op::Change, Op::Save],
        ),
        (Plan::DieAfter { n: 1 }, vec![Op::Change]),
    ];
    for (plan, ops) in cuts {
        let mut h = harness(SLOTS);
        let (top, ours, by) = architect(&mut h);
        let (a, wa) = h.add_by(under(top, "a", "plain"), &by);
        h.arm(plan);
        let now = h.now();
        let cancel = vec![(a, Asked::Cancel)];
        let done = h
            .dm()
            .change(now, Some("It is not needed now."), &Actor::Owner, cancel.clone());
        assert!(
            matches!(done, Err(Failed::Stopped { kept: false, .. })),
            "the driver did not stop having kept nothing: {plan:?} {done:?}"
        );
        assert_eq!(h.ops(), ops, "the cut is not after the cancel: {plan:?}");
        let kept = h.reader.load(wa).expect("the work loads");
        assert_eq!(kept.records.cancels, Vec::new(), "the cancel is kept: {plan:?}");
        let root = h.reader.load(ours).expect("the work loads");
        let written = |work: &Work| {
            (work.records.written.iter())
                .filter(|w| w.block.as_str() == "happened")
                .count()
        };
        assert_eq!(written(&root), 0, "the entry is kept: {plan:?}");
        h.restart();
        assert_eq!(told(&h, ours), Vec::<String>::new(), "opened again: {plan:?}");
        h.changes_by(cancel, "It is not needed now.", &Actor::Owner);
        assert_eq!(
            told(&h, ours),
            [cancelled(a, "a", "the owner", "It is not needed now.")],
            "{plan:?}"
        );
    }
}

// Opening the driver again tells the architect nothing, whatever happened before: what the architect watches is worked
// out of the records as the driver opens, and what it was told is kept with what caused it. Fails where an entry is
// added as the driver opens.
#[test]
fn opening_the_driver_again_tells_the_architect_nothing() {
    let mut h = harness(SLOTS);
    let (top, ours, by) = architect(&mut h);
    let (a, wa) = h.add_by(under(top, "a", "plain"), &by);
    h.on_by(wa, Event::Resumed, &by);
    h.through(wa);
    let (b, _) = h.add_by(under(top, "b", "plain"), &by);
    h.changes_by(vec![(b, Asked::Cancel)], "Done another way.", &Actor::Owner);
    let before = told(&h, ours);
    assert_eq!(
        before,
        [
            ended(a, "a", "Merge"),
            cancelled(b, "b", "the owner", "Done another way.")
        ]
    );
    h.restart();
    assert_eq!(told(&h, ours), before);
    h.outside("main", "Main is at 2.");
    assert_eq!(told(&h, ours), before, "nothing came to be since");
}
