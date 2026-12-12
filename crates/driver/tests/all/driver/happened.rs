//! What happened in a project, told to its architect ([`driver::watched`]): each call of the driver that keeps
//! something adds to the record of what happened of the project's root one entry for each thing its architect watches
//! that came to be, in the same scope of the store as what caused it, and none for what the architect's own acts made;
//! opening the driver again adds one for each thing the opening itself caused, and none for what stood before. A batch
//! of the architect's acts (the tool `act`) is such a call, made by the architect.

use driver::batch::{Adding, BatchAct, Changing, Named};
use driver::entries::HAPPENED;
use driver::{Asked, NewItem};
use flow::{Source, compile};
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

// The owner cancels an item of the project, its work lets go of what it held and the owner says something in its talk,
// which change its records and not its end, the engine starts again, then the owner reopens it and cancels it again:
// the architect is told of each cancel once, and of nothing between them but the slot free that the reopening leaves.
// Fails where the words in the talk of an item whose end was told tell its end again, or where the second cancel, after
// the reopening, is not told.
#[test]
fn an_item_cancelled_reopened_and_cancelled_again_tells_the_architect_of_each_cancel_once() {
    let mut h = harness(SLOTS);
    let (top, ours, by) = architect(&mut h);
    let (a, wa) = h.add_by(under(top, "a", "plain"), &by);
    let todos = h.changes_by(vec![(a, Asked::Cancel)], "It is not needed now.", &Actor::Owner);
    let first = cancelled(a, "a", "the owner", "It is not needed now.");
    assert_eq!(told(&h, ours), std::slice::from_ref(&first));
    // What the work held outside is let go of, which changes its records and not its end.
    h.released(todos);
    h.on(
        wa,
        Event::Talked {
            who: work::talk::Who::Owner,
            after: 0,
            text: "Keep it for later.".to_string(),
        },
    );
    h.outside("main", "Main is at 2.");
    assert_eq!(
        told(&h, ours),
        std::slice::from_ref(&first),
        "words in its talk tell nothing"
    );
    // The engine starts again: the end stands for what stood before, and is kept apart as the driver opens.
    h.restart();
    assert_eq!(told(&h, ours), std::slice::from_ref(&first), "opened again");
    // Reopened, the item is paused, and could start: the slot free is told, as what followed from the reopening.
    h.changes_by(vec![(a, Asked::Reopen)], "It is needed after all.", &Actor::Owner);
    let free = format!("A slot of the project came free while 1 of its items could start, the first {a} \"a\".");
    assert_eq!(told(&h, ours), [first.clone(), free.clone()], "a reopening is no entry");
    h.changes_by(vec![(a, Asked::Cancel)], "Not needed again.", &Actor::Owner);
    let second = cancelled(a, "a", "the owner", "Not needed again.");
    assert_eq!(told(&h, ours), [first, free, second]);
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

// A work of the project reaches the limit of its returns, where its run waits for the owner to let it go on: the
// architect is told once, naming the item and the cell, and not again while the work waits or as it goes on. Fails
// where the stop is not told, or is told again at another call.
#[test]
fn a_work_that_reaches_a_limit_tells_the_architect_once() {
    let mut h = harness(SLOTS);
    let (top, ours, by) = architect(&mut h);
    let (a, wa) = h.add_by(under(top, "a", "plain"), &by);
    h.on(wa, wrote("request", Outsider::Person, None));
    h.on_by(wa, Event::Resumed, &by);
    assert_eq!(told(&h, ours), Vec::<String>::new(), "nothing is at a limit yet");
    let limit = h.at_limit(wa);
    let stop = format!("{a} \"a\" waits at the limit of write.");
    assert_eq!(told(&h, ours), std::slice::from_ref(&stop));
    h.outside("main", "Main is at 2.");
    assert_eq!(
        told(&h, ours),
        std::slice::from_ref(&stop),
        "told once while the work waits"
    );
    // The run is let go on: the work is told nothing more of the stop it left.
    h.answer(wa, limit);
    assert_eq!(told(&h, ours), [stop], "nothing is told as the work goes on");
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

// Opening the driver again tells the architect nothing that stood before: what the architect watches is worked out of
// the records as the driver opens, and what it was told is kept with what caused it. Fails where an entry is added as
// the driver opens where the opening caused nothing.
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

/// The flow of a project's architect that keeps the items by the tool `act`: its items stand at a root, it keeps the
/// record of what happened, as the repository's file of it defines it, and its one cell, an agent's, runs as the work
/// is first let on, and may ask for calls.
fn acting_keeper() -> flow::Compiled {
    let flow = r#"
        name = "keeper"
        root = true
        order = ["keep"]
        data = ["happened"]
        [limits]
        runs = 3
        returns = 8
        calls = 8
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/notes.toml", ""),
        START_BLOCK,
        (
            "../data/happened.toml",
            include_str!("../../../../../flow/data/happened.toml"),
        ),
    ];
    let keep = r#"
        title = "Keep"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Keep the project's items."
        watches = ["start", "happened"]
        reads = ["notes"]
        outputs = ["notes"]

        [kinds]
        start = "last_and_latest"
        happened = { latest_entries = 20 }
        notes = "latest"
    "#;
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("keep", keep)]),
        files: beside_with(&parts),
    };
    let mut has = has();
    has.sources.insert(HAPPENED.to_string());
    has.texts = driver::texts();
    compile(&source, &has).expect("the flow of the architect that acts compiles")
}

/// The architect's round asks for a batch of the tool `act`: its call.
fn asks_a_batch(h: &mut H, root: WorkNumber) -> HaltId {
    let ask = engine::Ask::Tool {
        name: driver::batch::ACT.to_string(),
        input: "{\"why\": \"the test's\", \"acts\": []}".to_string(),
    };
    h.returns(root, Came::asks(vec![ask]));
    let halted = &h.d().work(root).expect("the root").work.records.halted;
    halted.last().expect("the round asked for a call").halt
}

/// An add of a batch: an item of this title on the flow `plain`, under this item.
fn adding(title: &str, under: ItemNumber) -> BatchAct {
    BatchAct::Add(Adding {
        title: title.to_string(),
        level: "1".to_string(),
        flow: "plain".to_string(),
        under: vec![Named::Item(under)],
        ..Adding::default()
    })
}

/// The cancel of an item, as an act of a batch.
fn cancelling(item: ItemNumber) -> BatchAct {
    BatchAct::Change {
        item: Named::Item(item),
        change: Changing::Cancel,
    }
}

/// The words of the entry that tells the architect of a project that an item of another project, which an item of its
/// own depends on, was cancelled by the architect of that project, as the repository's file of the record gives them.
fn cancelled_elsewhere(item: ItemNumber, title: &str, other: ItemNumber, other_title: &str, why: &str) -> String {
    format!(
        "{other} \"{other_title}\" of the project {PROJECT}, which {item} \"{title}\" depends on, was cancelled by the \
         architect of {PROJECT}. Why: {why}"
    )
}

/// Two projects, each with its architect on the flow that acts, as [`two_projects`] makes them.
struct TwoProjects {
    /// The root of the tests' project.
    top: ItemNumber,
    /// The work of that root, the project's architect.
    ours: WorkNumber,
    /// The work of the root of the project `two`, that project's architect.
    theirs: WorkNumber,
    /// The item `x` of the tests' project, with its work.
    x: (ItemNumber, WorkNumber),
    /// The item `y` of the project `two`, which depends on `x`.
    y: ItemNumber,
    /// The call of the tool `act` the round of the tests' project's architect asked for.
    call: HaltId,
}

/// The tests' project and the project `two`, each with its root on the flow that acts, and the items `x` of the
/// first and `y` of the second, which depends on `x`, each under its project's root, all added by the owner; the
/// architect of the tests' project let on, its round asking for a batch.
fn two_projects(h: &mut H) -> TwoProjects {
    let (top, ours) = h.add(root(PROJECT));
    let (two, theirs) = h.add(root("two"));
    let x = h.add(under(top, "x", "plain"));
    let (y, _) = h.add(NewItem {
        project: "two".to_string(),
        depends_on: vec![x.0],
        ..under(two, "y", "plain")
    });
    h.let_on(ours);
    let call = asks_a_batch(h, ours);
    TwoProjects {
        top,
        ours,
        theirs,
        x,
        y,
        call,
    }
}

// The architect of a project makes a batch on the project's own items, adding one and cancelling one the owner added:
// the architect is told nothing of it, as the batch is made or at a later call of the driver, which works out what the
// architect watches from the batch on. Fails where the architect is told of its own batch, then or later.
#[test]
fn the_architects_own_batch_tells_it_nothing_then_or_later() {
    let mut h = H::with(vec![acting_keeper(), plain()]);
    let (top, ours) = h.add(root(PROJECT));
    let (a, wa) = h.add(under(top, "a", "plain"));
    h.let_on(ours);
    let call = asks_a_batch(&mut h, ours);
    let before = told(&h, ours);
    let acts = vec![adding("b", top), cancelling(a)];
    let batched = h.act_batch(ours, call, "It is not needed now.", acts);
    assert!(batched.made(), "{batched:?}");
    let cancelled = h.d().work(wa).expect("the work is there").work.records.cancels.clone();
    assert_eq!(cancelled.len(), 1, "the batch cancelled the item");
    assert_eq!(told(&h, ours), before, "the architect is told of its own batch");
    h.outside("main", "Main is at 2.");
    assert_eq!(
        told(&h, ours),
        before,
        "a later call tells the architect of its own batch"
    );
}

// The architect of a project cancels in a batch an item that an item of another project depends on: the architect of
// that other project is told once, naming both items, the architect that cancelled it and the first words of why; the
// architect that made the batch is told nothing. Fails where the other project is not told, is told twice, or the
// batch's own project is told.
#[test]
fn a_batch_tells_another_projects_architect_of_an_item_it_depends_on_cancelled() {
    let mut h = H::with(vec![acting_keeper(), plain()]);
    let two = two_projects(&mut h);
    let ours_before = told(&h, two.ours);
    assert_eq!(told(&h, two.theirs), Vec::<String>::new());
    let why = "The greeting is done another way.";
    let batched = h.act_batch(two.ours, two.call, why, vec![cancelling(two.x.0)]);
    assert!(batched.made(), "{batched:?}");
    let elsewhere = cancelled_elsewhere(two.y, "y", two.x.0, "x", why);
    assert_eq!(told(&h, two.theirs), std::slice::from_ref(&elsewhere));
    assert_eq!(
        told(&h, two.ours),
        ours_before,
        "the architect is told of its own batch"
    );
    h.outside("main", "Main is at 2.");
    assert_eq!(told(&h, two.theirs), [elsewhere], "told once");
}

/// A stop in the batch's write, or after it but before the call that made it ends, as `plan` puts it, the store having
/// made the calls `ops` by then, keeps neither the batch, nor the call's result, nor the entry it causes in another
/// project. The driver says it kept nothing; opened again, it tells nothing, the call is given again, and the batch made
/// anew is told once.
fn a_stop_in_a_batchs_call_keeps_nothing(plan: Plan, ops: Vec<Op>) {
    let why = "The greeting is done another way.";
    let mut h = H::with(vec![acting_keeper(), plain()]);
    let two = two_projects(&mut h);
    let acts = || vec![adding("b", two.top), cancelling(two.x.0)];
    let works = h.reader.works().expect("the works are read").len();
    h.arm(plan);
    let now = h.now();
    let done = (h.dm()).act_batch(now, (two.ours, two.call), why, acts(), |batched| format!("{batched:?}"));
    assert!(
        matches!(done, Err(Failed::Stopped { kept: false, .. })),
        "the driver did not stop having kept nothing: {done:?}"
    );
    assert_eq!(h.ops(), ops, "the cut is not where the test puts it");
    let x = h.reader.load(two.x.1).expect("the work loads");
    assert_eq!(x.records.cancels, Vec::new(), "the cancel is kept");
    let heads = h.reader.works().expect("the works are read");
    assert_eq!(heads.len(), works, "the add is kept");
    let ours = h.reader.load(two.ours).expect("the work loads");
    assert_eq!(ours.results.get(&two.call), None, "the call's result is kept");
    let theirs = h.reader.load(two.theirs).expect("the work loads");
    let written = (theirs.records.written.iter())
        .filter(|w| w.block.as_str() == HAPPENED)
        .count();
    assert_eq!(written, 0, "the entry is kept");
    h.restart();
    assert_eq!(told(&h, two.theirs), Vec::<String>::new(), "opened again");
    let batched = h.act_batch(two.ours, two.call, why, acts());
    assert!(batched.made(), "{batched:?}");
    let elsewhere = cancelled_elsewhere(two.y, "y", two.x.0, "x", why);
    assert_eq!(told(&h, two.theirs), [elsewhere]);
}

// The store fails at the batch's change, its add written: the batch, its result and its entry in another project are
// not kept. Fails where any of them is kept without the others, or the driver says otherwise of what it kept.
#[test]
fn a_stop_at_a_batchs_change_keeps_neither_the_batch_nor_its_entries() {
    let plan = Plan::Fail {
        op: Some(Op::Change),
        n: 1,
        on: false,
    };
    a_stop_in_a_batchs_call_keeps_nothing(plan, vec![Op::Add, Op::Change]);
}

// The process stops right after the batch's add: as above.
#[test]
fn a_stop_after_a_batchs_add_keeps_neither_the_batch_nor_its_entries() {
    a_stop_in_a_batchs_call_keeps_nothing(Plan::DieAfter { n: 1 }, vec![Op::Add]);
}

// The store fails at every save after the batch's write, before the call that made it ends: as above.
#[test]
fn a_stop_after_a_batchs_write_keeps_neither_the_batch_nor_its_entries() {
    let plan = Plan::Fail {
        op: Some(Op::Save),
        n: 1,
        on: true,
    };
    a_stop_in_a_batchs_call_keeps_nothing(plan, vec![Op::Add, Op::Change, Op::Save]);
}

// The architect cancels in a batch an item that another item's pause waits for, the owner having added both: the
// architect is told that the pause is over, which followed from its cancel, and nothing of the cancel itself, its own
// act. Fails where the architect's own call tells it nothing of its project, or tells it of its own act.
#[test]
fn the_architects_own_batch_tells_it_what_followed_from_its_acts() {
    let mut h = H::with(vec![acting_keeper(), plain()]);
    let (top, ours) = h.add(root(PROJECT));
    let (b, _) = h.add(under(top, "b", "plain"));
    let waiting = NewItem {
        waits_for: vec![b],
        why: Some("It waits for b.".to_string()),
        ..under(top, "c", "plain")
    };
    let (c, _) = h.add(waiting);
    h.let_on(ours);
    let call = asks_a_batch(&mut h, ours);
    let mut wanted = told(&h, ours);
    let batched = h.act_batch(ours, call, "Done another way.", vec![cancelling(b)]);
    assert!(batched.made(), "{batched:?}");
    wanted.push(format!(
        "Every item the pause of {c} \"c\" waited for has merged or was cancelled: {b} \"b\"."
    ));
    assert_eq!(told(&h, ours), wanted);
    h.outside("main", "Main is at 2.");
    assert_eq!(told(&h, ours), wanted, "a later call tells it again");
}

/// What the record of what happened of the work says, each entry in order, as this driver holds it.
fn told_by(driver: &Driver, work: WorkNumber) -> Vec<String> {
    let kept = driver.work(work).expect("the work is there");
    let versions = decide::versions(&kept.work.records);
    (versions.get(&HAPPENED.into()).into_iter().flatten())
        .map(|v| {
            (kept.work.contents.get(&(HAPPENED.into(), v.at)))
                .map(|c| c.to_string())
                .expect("each version has its text")
        })
        .collect()
}

// A work of the project that a round of runs, whose records the engine cannot hold as it starts: the store gives its
// rounds no times, as no store that checks what it keeps gives them. The opening holds the work at fault, which the
// opening itself caused, and the architect is told so once, by the opening. The engine then adds the observation that
// says what it refused: the architect is told of it at the next call that keeps something, once. A work whose records
// went wrong before the stop is no such case: its records grew only through the engine, which told it as it happened.
// Fails where what the opening caused is taken as what stood before and never told, where the observation the engine
// added is not told, or where either is told twice.
#[test]
fn what_the_opening_causes_and_an_observation_of_the_engine_are_told() {
    let mut h = harness(SLOTS);
    let (top, ours, _) = architect(&mut h);
    let (a, wa) = h.add(under(top, "a", "plain"));
    h.let_on(wa);
    let before = told(&h, ours);
    let now = h.now();
    let (opened, _) = open_on_flows(&h.db, Plan::Untimed { work: wa }, h.flows.clone(), now);
    let (mut driver, _) = opened.expect("the driver opens, though the records of one work cannot be held");
    let decision = driver.view(wa).expect("the work is there").decision;
    assert!(matches!(decision, Decision::Fault(_)), "{decision:?}");
    let mut wanted = before;
    wanted.push(format!("{a} \"a\" is stuck: its records cannot be read as a work's."));
    assert_eq!(told_by(&driver, ours), wanted);
    assert_eq!(driver.note_unreadable(now, PROJECT), Ok(true));
    (driver.outside(now, PROJECT, "main", "Main is at 2.")).expect("the driver takes what the outside says");
    wanted.push("The engine added the observation O1: A work the engine could not hold".to_string());
    assert_eq!(told_by(&driver, ours), wanted);
    (driver.outside(now, PROJECT, "main", "Main is at 3.")).expect("the driver takes what the outside says");
    assert_eq!(told_by(&driver, ours), wanted, "told once");
}

/// What the engine read of a nightly workflow of the project: its run of this number failed on main, at this time.
fn nightly_failed(workflow: &str, run: u64, at: u64) -> store::NightlyRead {
    store::NightlyRead {
        project: PROJECT.to_string(),
        workflow: workflow.to_string(),
        read_at: Time(at),
        state: store::NightlyState::Failed,
        run: Some(store::NightlyRun {
            id: run,
            url: format!("https://github.example/runs/{run}"),
            commit: format!("{run:040x}"),
            at: Time(at),
        }),
        why: None,
        held: false,
        found: None,
    }
}

// A nightly workflow the project declares fails on main: the architect is told once, naming the workflow and the run,
// at the next call of the driver that keeps something. A workflow that had failed as the engine was told what the
// project declares is not told, as that stood before. Fails where the failure is not told, is told twice, or what stood
// as the declaration was taken is told.
#[test]
fn a_nightly_workflow_that_fails_on_main_tells_the_architect_once() {
    let mut h = harness(SLOTS);
    let (_, ours, _) = architect(&mut h);
    let before = told(&h, ours);
    (h.dm().keep_nightly(nightly_failed("weekly.yml", 1, START))).expect("the reading is kept");
    let declared = ["nightly.yml".to_string(), "weekly.yml".to_string()];
    h.dm().declare_nightly(PROJECT, &declared);
    h.outside("main", "Main is at 2.");
    assert_eq!(told(&h, ours), before, "what stood as the declaration was taken");
    (h.dm().keep_nightly(nightly_failed("nightly.yml", 2, START + 1))).expect("the reading is kept");
    h.outside("main", "Main is at 3.");
    let mut wanted = before;
    wanted
        .push("The nightly workflow nightly.yml failed on main, in the run https://github.example/runs/2.".to_string());
    assert_eq!(told(&h, ours), wanted);
    h.outside("main", "Main is at 4.");
    assert_eq!(told(&h, ours), wanted, "told once");
}
