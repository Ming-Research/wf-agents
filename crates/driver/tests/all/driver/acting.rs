//! The batch of the tool `act`, by which a project's architect, the work of the project's root, keeps the project's
//! items (module `batch`): its acts work on copies and are made all of them or none, every refusal said at once; a
//! batch made is kept with the call's result in one scope of the store, each act with the architect of the project, the
//! run and the call; an add names its item for the later acts by its place among the batch's adds; and an act reaches
//! only the project's own items, on the root only a talk and the items the root depends on.

use decide::{BlockId, CellId};
use driver::NewItem;
use driver::batch::{Adding, BatchAct, BatchRefused, Batched, Changing, Named, OutOfReach, Refusal};
use engine::{Ask, Question, Way};
use flow::Compiled;
use store::ItemChange;
use work::{Actor, Work};

use super::*;

/// The flow of a project's root: one agent's cell, which keeps the items and asks for calls, on a flow whose items
/// stand at a root and that has no cell that ends its work.
fn keeper() -> Compiled {
    let flow = r#"
        name = "keeper"
        root = true
        order = ["keep"]
        [limits]
        runs = 3
        returns = 8
        calls = 8
    "#;
    let parts = [("lines/main.toml", ""), ("blocks/notes.toml", ""), START_BLOCK];
    let keep = r#"
        title = "Keep"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Keep the project's items."
        watches = ["start"]
        reads = ["notes"]
        outputs = ["notes"]

        [kinds]
        start = "last_and_latest"
        notes = "latest"
    "#;
    compiled(flow, &parts, &[("keep", keep)])
}

/// The questions block of a cell's own, written by the engine's source of answers.
const QUESTIONS: &str = r#"
from = "answer"
shown = true

[writes]
text = "{question}, {version}: {option}, {does}."
asked = "{question}, {version}: {ask}{options}{recommends}{waits}"
asked_anew = "{question}, {version} for {was}: {ask}{options}{recommends}{waits}"
option = " [{option}. {does}]"
recommends = " Recommends {option}."
waits = " Waits."
goes_on = " Goes on."
withdrawn = "{question}, {version}: {was} withdrawn.{reason}"
why = " Why: {why}"
"#;

/// The words block of a cell's own, written by the engine's source of the owner's words.
const WORDS: &str = r#"
from = "words"

[writes]
owner = "The owner: {words}"
reply = "{reply}"
"#;

/// A flow of one agent's cell that plans the work and asks the owner questions of its own, one of which, `split`, its
/// file names as the question in which it asks how its work is to be split.
fn splitting() -> Compiled {
    let flow = r#"
        name = "splitting"
        order = ["plan"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/text.toml", ""),
        ("blocks/plan_questions.toml", QUESTIONS),
        ("blocks/plan_words.toml", WORDS),
        START_BLOCK,
    ];
    let plan = r#"
        title = "Plan"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Plan the work, and ask how it is to be split."
        split_question = "split"
        watches = ["start", "plan_questions", "plan_words"]
        reads = ["text"]
        outputs = ["text", "plan_questions", "plan_words"]

        [kinds]
        start = "last_and_latest"
        plan_questions = "all"
        plan_words = "all"
        text = "latest"
    "#;
    compiled(flow, &parts, &[("plan", plan)])
}

/// The tests' harness with the flows of a root and of a work that asks how it is split, beside the others.
fn harness() -> H {
    H::with(vec![plain(), deliver(), keeper(), splitting()])
}

/// The project's root, let on: its keeper's round is under way.
fn root(h: &mut H) -> (ItemNumber, WorkNumber) {
    let (item, work) = h.add(NewItem {
        root: true,
        why: Some("The root of the project.".to_string()),
        ..new_item("Keep the project", &[], "keeper")
    });
    h.let_on(work);
    (item, work)
}

/// The root's round asks for a batch: its call.
fn asks(h: &mut H, root: WorkNumber) -> HaltId {
    asks_many(h, root, 1)[0]
}

/// The root's round asks for this many batches in one return: their calls, in the order asked.
fn asks_many(h: &mut H, root: WorkNumber, many: usize) -> Vec<HaltId> {
    let ask = Ask::Tool {
        name: driver::batch::ACT.to_string(),
        input: "{\"why\": \"the test's\", \"acts\": []}".to_string(),
    };
    h.returns(root, Came::asks(vec![ask; many]));
    let halted = &h.d().work(root).expect("the root").work.records.halted;
    halted[halted.len() - many..].iter().map(|halted| halted.halt).collect()
}

/// An item of the project, standing under the item `under`, added paused by the owner.
fn under(h: &mut H, title: &str, under: ItemNumber) -> (ItemNumber, WorkNumber) {
    h.add(NewItem {
        under: vec![under],
        ..new_item(title, &[], "plain")
    })
}

/// An item of another project, under a home of that project.
fn of_another_project(h: &mut H, title: &str) -> (ItemNumber, WorkNumber) {
    h.add(NewItem {
        project: "two".to_string(),
        ..new_item(title, &[], "plain")
    })
}

/// The item as the driver holds it.
fn item(h: &H, number: ItemNumber) -> store::Item {
    (h.d().works())
        .find(|kept| kept.head.item == number)
        .expect("the item is there")
        .item
        .clone()
}

/// The work of the item.
fn work_of(h: &H, number: ItemNumber) -> WorkNumber {
    (h.d().works())
        .find(|kept| kept.head.item == number)
        .expect("the item is there")
        .head
        .number
}

/// The number the next item added is given.
fn next_item(h: &H) -> ItemNumber {
    let last = h.d().works().map(|kept| kept.head.item).max().expect("an item");
    ItemNumber(last.0 + 1)
}

/// An add of the batch, of this title on this flow, under these items.
fn adding(title: &str, flow: &str, under: Vec<Named>) -> BatchAct {
    BatchAct::Add(Adding {
        title: title.to_string(),
        level: "1".to_string(),
        flow: flow.to_string(),
        under,
        follow: true,
        ..Adding::default()
    })
}

/// The refusals of a batch, each by the place of the act it refuses, none for the whole batch.
fn refusals(batched: &Batched) -> Vec<(Option<usize>, BatchRefused)> {
    (batched.refused.iter())
        .map(|refusal| (refusal.at, refusal.why.clone()))
        .collect()
}

/// The refusal of the act at this place for what it may not reach.
fn out(at: usize, why: OutOfReach) -> (Option<usize>, BatchRefused) {
    (Some(at), BatchRefused::OutOfReach(why))
}

/// The run of the root's call.
fn run_of(h: &H, root: WorkNumber, call: HaltId) -> RunId {
    let records = &h.d().work(root).expect("the root").work.records;
    (records.halted.iter())
        .find(|halted| halted.halt == call)
        .expect("the call")
        .run
}

// An add names its item by its place among the batch's adds (`as` in the request), and a later act of the batch names
// the item by it: here a deliver item under the root, a work under the deliver item, and the deliver item let on, all
// in one batch. The result says the number each add got, which is the number the store gave; the call's result is kept
// with the work that asked, and each change the batch made is kept as the architect's, with the run and the call.
#[test]
fn a_batch_adds_items_named_by_their_place_and_says_the_number_each_got() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let call = asks(&mut h, keeper);
    let first = next_item(&h);
    let acts = vec![
        adding("Deliver the greeting", "deliver", vec![Named::Item(root)]),
        adding("Greet the user", "plain", vec![Named::Added(0)]),
        BatchAct::Resume { item: Named::Added(0) },
    ];
    let batched = h.act_batch(keeper, call, "The greeting is the next thing to deliver.", acts);
    assert!(batched.made(), "{batched:?}");
    let (deliver, greet) = (first, ItemNumber(first.0 + 1));
    assert_eq!(batched.added, [deliver, greet]);
    assert!(item(&h, root).depends_on.contains(&deliver));
    assert_eq!(item(&h, deliver).depends_on, [greet]);
    assert_eq!(item(&h, greet).project.as_deref(), Some(PROJECT));
    let delivering = h.d().work(work_of(&h, deliver)).expect("the deliver item's work");
    assert!(!decide::paused(&delivering.work.records), "the deliver item is let on");
    let greeting = h.d().work(work_of(&h, greet)).expect("the work's");
    let pause = decide::pause(&greeting.work.records).expect("a work added is paused");
    assert_eq!(
        pause.why.as_deref(),
        Some("The greeting is the next thing to deliver."),
        "an add with no words of its pause is paused for the batch's reason"
    );
    let architect = Actor::Architect {
        project: PROJECT.to_string(),
        work: keeper.0,
        run: run_of(&h, keeper, call),
        call,
    };
    let root_item = item(&h, root);
    let added_under = (root_item.changes.iter())
        .find(|change| change.what == ItemChange::DependsOn(deliver))
        .expect("the root came to depend on the deliver item");
    assert_eq!(added_under.by.as_ref(), Some(&architect));
    let resumed = (delivering.work.acted.values())
        .find(|acted| acted.why.as_deref() == Some("The greeting is the next thing to deliver."))
        .expect("the letting on keeps the batch's reason");
    assert_eq!(resumed.by, architect);
    let kept = h.d().work(keeper).expect("the root").work;
    assert_eq!(kept.results.get(&call), Some(&format!("{batched:?}")));
}

// A batch with an act that is refused makes nothing: not even the acts before it. Every act refused is said at once,
// each by its place, the acts after a refused one being judged as well; the only thing kept is the call's result.
#[test]
fn a_refused_batch_makes_nothing_and_says_every_refusal() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, _) = under(&mut h, "Greet the user", root);
    let (other, _) = of_another_project(&mut h, "Say goodbye");
    let call = asks(&mut h, keeper);
    let before: Vec<store::Item> = h.d().works().map(|kept| kept.item.clone()).collect();
    let others_before: Vec<Work> = (h.d().works())
        .filter(|kept| kept.head.number != keeper)
        .map(|kept| kept.work.clone())
        .collect();
    let acts = vec![
        BatchAct::Change {
            item: Named::Item(own),
            change: Changing::Title("Greet the user by name".to_string()),
        },
        adding(" ", "plain", vec![Named::Item(root)]),
        BatchAct::Change {
            item: Named::Item(ItemNumber(999)),
            change: Changing::Title("Nothing".to_string()),
        },
        BatchAct::Pause {
            item: Named::Item(other),
            why: "Wait.".to_string(),
            waits_for: Vec::new(),
        },
    ];
    let batched = h.act_batch(keeper, call, "Tidy the items.", acts);
    assert_eq!(
        refusals(&batched),
        [
            (Some(1), BatchRefused::Failed(Failed::BlankTitle)),
            (Some(2), BatchRefused::Failed(Failed::NoSuchItem(ItemNumber(999)))),
            out(3, OutOfReach::OtherProject(other)),
        ]
    );
    let after: Vec<store::Item> = h.d().works().map(|kept| kept.item.clone()).collect();
    assert_eq!(after, before, "the change before the refusals was not made");
    let others_after: Vec<Work> = (h.d().works())
        .filter(|kept| kept.head.number != keeper)
        .map(|kept| kept.work.clone())
        .collect();
    assert_eq!(others_after, others_before);
    let kept = h.d().work(keeper).expect("the root").work;
    assert_eq!(kept.results.get(&call), Some(&format!("{batched:?}")));
}

// A call whose batch was made is answered in the same write as the batch: after a stop it is not given again, its
// result stands as it was, and the items it added are there once. Given to the driver again, it is refused, and changes
// nothing.
#[test]
fn a_call_answered_before_a_stop_is_not_given_again_and_its_batch_is_not_made_twice() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let call = asks(&mut h, keeper);
    let acts = vec![adding("Greet the user", "plain", vec![Named::Item(root)])];
    let batched = h.act_batch(keeper, call, "The greeting comes first.", acts.clone());
    assert!(batched.made(), "{batched:?}");
    let items = h.d().works().count();
    h.restart();
    let pending = h.d().pending();
    assert!(
        !pending
            .iter()
            .any(|todo| matches!(todo.effect, Effect::Halt { halt, .. } if halt == call)),
        "the call answered is given again: {pending:?}"
    );
    assert_eq!(h.d().works().count(), items);
    let kept = h.d().work(keeper).expect("the root").work;
    assert_eq!(kept.results.get(&call), Some(&format!("{batched:?}")));
    let refused = h.refused(|driver, now| {
        driver
            .act_batch(now, (keeper, call), "again", acts, |_| String::new())
            .map(drop)
    });
    assert_eq!(refusal(refused), engine::Refused::AlreadyDone(call));
}

// An act reaches only the items of the project whose root asks: a change, a talk and an add under an item of another
// project are each refused, and so is an act on an item there is none of.
#[test]
fn an_act_reaches_only_the_projects_own_items() {
    let mut h = harness();
    let (_, keeper) = root(&mut h);
    let (other, _) = of_another_project(&mut h, "Say goodbye");
    let call = asks(&mut h, keeper);
    let acts = vec![
        BatchAct::Change {
            item: Named::Item(other),
            change: Changing::Title("Say goodbye politely".to_string()),
        },
        BatchAct::Talk {
            item: Named::Item(other),
            after: 0,
            text: "Is this needed?".to_string(),
        },
        adding("Wave", "plain", vec![Named::Item(other)]),
        BatchAct::Follow {
            item: Named::Item(ItemNumber(999)),
        },
    ];
    let batched = h.act_batch(keeper, call, "Look after the items.", acts);
    assert_eq!(
        refusals(&batched),
        [
            out(0, OutOfReach::OtherProject(other)),
            out(1, OutOfReach::OtherProject(other)),
            out(2, OutOfReach::OtherProject(other)),
            (Some(3), BatchRefused::Failed(Failed::NoSuchItem(ItemNumber(999)))),
        ]
    );
}

// On the project's root the architect only says something in its talk and changes which items it depends on: a pause,
// a letting on, a cancel, a change of its title, a text written and a follow are each refused, all said at once; a
// talk and a dependency are made.
#[test]
fn on_the_root_only_a_talk_and_its_dependencies_are_taken() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (elsewhere, _) = h.add(new_item("Greet the user", &[], "plain"));
    let call = asks(&mut h, keeper);
    let on_root = Named::Item(root);
    let acts = vec![
        BatchAct::Pause {
            item: on_root,
            why: "Wait.".to_string(),
            waits_for: Vec::new(),
        },
        BatchAct::Resume { item: on_root },
        BatchAct::Change {
            item: on_root,
            change: Changing::Cancel,
        },
        BatchAct::Change {
            item: on_root,
            change: Changing::Title("Keep it all".to_string()),
        },
        BatchAct::Write {
            item: on_root,
            block: BlockId::from("notes"),
            content: "Notes.".to_string(),
        },
        BatchAct::Follow { item: on_root },
    ];
    let batched = h.act_batch(keeper, call, "Change the root.", acts);
    let refused: Vec<_> = (0..6).map(|at| out(at, OutOfReach::OnRoot(root))).collect();
    assert_eq!(refusals(&batched), refused);
    let call = asks(&mut h, keeper);
    let acts = vec![
        BatchAct::Talk {
            item: on_root,
            after: 0,
            text: "The greeting stands under the root now.".to_string(),
        },
        BatchAct::Change {
            item: on_root,
            change: Changing::DependsOn(Named::Item(elsewhere)),
        },
    ];
    let batched = h.act_batch(keeper, call, "The greeting is the project's.", acts);
    assert!(batched.made(), "{batched:?}");
    assert!(item(&h, root).depends_on.contains(&elsewhere));
    let talked = &h.d().work(keeper).expect("the root").work.talked;
    assert_eq!(talked.len(), 1);
}

// An item of the project may depend on another project's item, and that item is drawn under none of the project's:
// making the dependency the main one is refused.
#[test]
fn another_projects_item_is_depended_on_and_never_drawn_under_an_item_of_the_project() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, _) = under(&mut h, "Greet the user", root);
    let (other, _) = of_another_project(&mut h, "Say goodbye");
    let call = asks(&mut h, keeper);
    let acts = vec![BatchAct::Change {
        item: Named::Item(own),
        change: Changing::DependsOn(Named::Item(other)),
    }];
    let batched = h.act_batch(keeper, call, "The greeting needs the goodbye.", acts);
    assert!(batched.made(), "{batched:?}");
    assert!(item(&h, own).depends_on.contains(&other));
    let call = asks(&mut h, keeper);
    let acts = vec![BatchAct::Change {
        item: Named::Item(own),
        change: Changing::Main(Named::Item(other)),
    }];
    let batched = h.act_batch(keeper, call, "Draw the goodbye under the greeting.", acts);
    assert_eq!(refusals(&batched), [out(0, OutOfReach::MainOfOther(other))]);
}

// No item is added on a flow whose items stand at a root: a project's root is the owner's to add.
#[test]
fn no_item_is_added_on_a_flow_whose_items_stand_at_a_root() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let call = asks(&mut h, keeper);
    let acts = vec![
        adding("Keep another", "keeper", vec![Named::Item(root)]),
        adding("Another home", HOME, vec![Named::Item(root)]),
    ];
    let batched = h.act_batch(keeper, call, "Add roots.", acts);
    assert_eq!(
        refusals(&batched),
        [
            out(0, OutOfReach::RootFlow("keeper".to_string())),
            out(1, OutOfReach::RootFlow(HOME.to_string())),
        ]
    );
}

// A work the engine paused, as it does each work going on as it starts again, is let on by the owner alone: the
// architect's letting on is refused.
#[test]
fn a_work_the_engine_paused_is_let_on_by_the_owner_alone() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, work) = under(&mut h, "Greet the user", root);
    h.let_on(work);
    let call = asks(&mut h, keeper);
    h.reopen();
    let held = decide::pause(&h.d().work(work).expect("the work").work.records).expect("the work is paused");
    assert_eq!(held.by, Pauser::Engine);
    let given = (h.d().pending().into_iter())
        .any(|todo| todo.work == keeper && matches!(todo.effect, Effect::Halt { halt, .. } if halt == call));
    assert!(given, "the root's call is given again");
    let acts = vec![BatchAct::Resume { item: Named::Item(own) }];
    let batched = h.act_batch(keeper, call, "Go on.", acts);
    assert_eq!(refusals(&batched), [out(0, OutOfReach::HeldByEngine(own))]);
}

/// A question the cell asks, with two options, waiting for the answer.
fn asked(name: &str) -> Question {
    Question::Asked {
        name: name.to_string(),
        waits: true,
        recommends: Some(1),
        ask: format!("Which way for {name}?"),
        options: vec![
            Way {
                does: "the short way".to_string(),
                follows: "less to read".to_string(),
            },
            Way {
                does: "the long way".to_string(),
                follows: "more to read".to_string(),
            },
        ],
        about: None,
        reasons: Default::default(),
    }
}

// Of the questions to the owner, the architect answers only the one in which a cell asks how its work is to be split,
// told apart by the name the cell's file gives it: an answer to another question of the same cell is refused, and the
// answer to that one is made.
#[test]
fn answer_split_answers_the_question_a_cell_names_for_splitting_and_no_other() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (planned, work) = h.add(NewItem {
        under: vec![root],
        ..new_item("Plan the greeting", &[], "splitting")
    });
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![asked("split"), asked("other")];
    h.returns(work, came);
    let kept = h.d().work(work).expect("the work");
    let version = |name: &str| {
        let at = (kept.work.records.questions.iter())
            .rfind(|q| q.name == name)
            .expect("the question is asked")
            .at;
        kept.question_version(&CellId::from("plan"), at).expect("its version")
    };
    let (split, other) = (version("split"), version("other"));
    let call = asks(&mut h, keeper);
    let acts = vec![BatchAct::AnswerSplit {
        item: Named::Item(planned),
        question: "other".to_string(),
        version: other,
        option: 1,
    }];
    let batched = h.act_batch(keeper, call, "Answer the other.", acts);
    assert_eq!(refusals(&batched), [out(0, OutOfReach::NotSplit("other".to_string()))]);
    let call = asks(&mut h, keeper);
    let acts = vec![BatchAct::AnswerSplit {
        item: Named::Item(planned),
        question: "split".to_string(),
        version: split,
        option: 2,
    }];
    let batched = h.act_batch(keeper, call, "Split it the long way.", acts);
    assert!(batched.made(), "{batched:?}");
    let answers = &h.d().work(work).expect("the work").work.records.answers;
    assert_eq!(answers.len(), 1);
}

// The calls of one return are told apart from those of another: a second call of the tool in a return is one the
// return asked after its first, which a return holds one of; a call of the next return is a first again.
#[test]
fn a_call_after_another_of_the_same_return_is_a_second_batch() {
    let mut h = harness();
    let (_, keeper) = root(&mut h);
    let calls = asks_many(&mut h, keeper, 2);
    assert!(!h.d().batch_asked_before(keeper, calls[0]));
    assert!(h.d().batch_asked_before(keeper, calls[1]));
    for call in &calls {
        h.act_batch(keeper, *call, "Nothing yet.", Vec::new());
    }
    let next = asks(&mut h, keeper);
    assert!(!h.d().batch_asked_before(keeper, next));
}

// A batch is held to how many open children it leaves an item with, as an act is, judged by what the whole batch
// leaves: past the most it is refused as a whole, naming the items the adds would have made by their numbers.
#[test]
fn a_batch_that_leaves_an_item_with_too_many_open_children_is_refused_as_a_whole() {
    let mut h = harness();
    h.dm().hold_children(driver::Children { warn: 1, most: 2 });
    let (root, keeper) = root(&mut h);
    let call = asks(&mut h, keeper);
    let first = next_item(&h);
    let acts = (0..3)
        .map(|n| adding(&format!("Part {n}"), "plain", vec![Named::Item(root)]))
        .collect();
    let batched = h.act_batch(keeper, call, "Three parts.", acts);
    let [Refusal { at: None, why }] = batched.refused.as_slice() else {
        panic!("the batch is refused as a whole: {batched:?}");
    };
    let BatchRefused::Failed(Failed::Crowded(crowded)) = why else {
        panic!("the batch is refused for the children it leaves: {why:?}");
    };
    assert_eq!(crowded[0].item, Some(root));
    assert_eq!(batched.added, [first, ItemNumber(first.0 + 1), ItemNumber(first.0 + 2)]);
    assert!(
        h.d().works().all(|kept| kept.head.item < first),
        "no item of the batch was added"
    );
}
