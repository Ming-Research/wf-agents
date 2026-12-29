//! What happened in a project, told to its architect ([`driver::watched`]): each call of the driver that keeps
//! something adds to the record of what happened of the project's root one entry for each thing its architect watches
//! that came to be, in the same scope of the store as what caused it, and none for what the architect's own acts made;
//! opening the driver again adds one for each thing the opening itself caused, and none for what stood before. A batch
//! of the architect's acts (the tool `act`) is such a call, made by the architect.

use std::path::Path;

use decide::BlockId;
use decide::run::Unmet;
use driver::batch::{Adding, BatchAct, Changing, Hearer, Named};
use driver::entries::HAPPENED;
use driver::{Asked, NewItem};
use flow::{Source, compile};
use rusqlite::Connection;
use store::Storage;
use work::remark::{Awaits, Reservation};
use work::{Actor, Handed, Question, Way, Work};

use super::entries::{entries, keeper, root};
use super::*;

/// The flow of an item that a writer, which may ask the owner, does and the merge ends, while its item runs: the
/// writer's questions are a datum of its own, made from the file every flow of the repository takes them from, and it
/// asks how its work is to be split in the question named `split`.
pub(super) fn asking() -> flow::Compiled {
    asking_with_merge_gate(false)
}

fn asking_with_merge_gate(merge_gate: bool) -> flow::Compiled {
    let mut flow = r#"
        name = "asking"
        order = ["write", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#
    .to_string();
    let mut parts = vec![
        ("lines/main.toml", ""),
        ("blocks/text.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        START_BLOCK,
        RUNNING_BLOCK,
        (
            "../data/of_a_cell/questions.toml",
            include_str!("../../../../../flow/data/of_a_cell/questions.toml"),
        ),
        (
            "../data/of_a_line/owner_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/owner_messages.toml"),
        ),
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text."
        watches = ["start", "write_questions", "main_owner_messages"]
        outputs = ["text", "write_questions"]
        split_question = "split"

        [kinds]
        start = "last_and_latest"
        write_questions = "all"
        main_owner_messages = { new_entries = 3 }
    "#;
    let mut merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["text"]
        outputs = ["merged"]
    "#
    .to_string();
    if !merge_gate {
        return compiled(&flow, &parts, &[("write", write), ("merge", &merge)]);
    }
    flow = flow.replace(
        "[\"write\", \"merge\"]",
        "[\"write\", \"check\", \"merge\"]\ndata = [\"asked\"]",
    );
    merge.push_str("\nrequires = { asked = \"answered\" }\n");
    merge = merge.replace("watches = [\"text\"]", "watches = [\"checked\"]");
    parts.extend([
        ("blocks/checked.toml", ""),
        (
            "../data/asked.toml",
            include_str!("../../../../../flow/data/asked.toml"),
        ),
    ]);
    let check = r#"
        title = "Check"
        kind = "agent"
        line = "main"
        task = "Check the text."
        watches = ["text"]
        outputs = ["checked"]

        [kinds]
        text = "latest"
    "#;
    let mut has = has();
    has.sources.insert("asked".to_string());
    let source = Source {
        flow,
        cells: test_support::texts(&[("write", write), ("check", check), ("merge", &merge)]),
        files: beside_with(&parts),
    };
    compile(&source, &has).expect("the flow with a merge gate compiles")
}

/// A harness with the flows of these tests, the project having this many slots.
fn harness(slots: usize) -> H {
    H::with_slots(vec![keeper(), plain(), asking()], slots)
}

/// The architect of the project, the work of its root: added by the owner and never opened, so that it runs no round.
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
pub(super) fn under(root: ItemNumber, title: &str, flow: &str) -> NewItem {
    NewItem {
        under: vec![root],
        ..new_item(title, &[], flow)
    }
}

/// An item of the project on the flow, standing under its root, added with its request written: its first run reads
/// both what starts it and the request, as the root runs and the item begins as it is added.
fn requested(root: ItemNumber, title: &str, flow: &str) -> NewItem {
    NewItem {
        writes: vec![first_write("request", None)],
        ..under(root, title, flow)
    }
}

/// What the record of what happened of the work says, each entry in order, but the entries of items added: each test of
/// the other kinds adds its items as it likes, and the entry of an add has a test of its own.
fn told(h: &H, work: WorkNumber) -> Vec<String> {
    let mut told = entries(h, work, "happened");
    told.retain(|entry| !entry.contains(" was added by "));
    told
}

/// The words of an entry, as the repository's file of the record (`flow/data/happened.toml`) gives them.
fn ended(item: ItemNumber, title: &str, cell: &str) -> String {
    format!("{item} \"{title}\" ended: its cell {cell} finished.")
}

fn cancelled(item: ItemNumber, title: &str, who: &str, why: &str) -> String {
    format!("{item} \"{title}\" was cancelled by {who}. Why: {why}")
}

/// A question the cell asks, which it waits for or not.
pub(super) fn question(name: &str, waits: bool) -> Question {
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
// itself, adding the item, is told nothing either, nor is the owner's opening it. Fails where the merge is not told,
// told twice, or told to another project.
#[test]
fn an_engine_merge_tells_the_projects_architect_once_and_no_other_project() {
    let mut h = harness(SLOTS);
    let (top, ours, by) = architect(&mut h);
    let (_, theirs) = h.add(root("two"));
    let (a, wa) = h.add_by(under(top, "a", "plain"), &by);
    h.open(a);
    assert_eq!(told(&h, ours), Vec::<String>::new(), "the architect's own acts");
    h.through(wa);
    assert_eq!(told(&h, ours), [ended(a, "a", "Merge")]);
    assert_eq!(told(&h, theirs), Vec::<String>::new());
}

// An item the owner or a session adds to the project is told the architect once, naming who added it; one the architect
// added, or one of another project, is not told, and the engine starting again tells none of them again. Fails where an
// add is not told, is told twice, or the architect is told of its own.
#[test]
fn an_item_another_adds_tells_the_architect_once_who_added_it() {
    let mut h = harness(SLOTS);
    let (top, ours, by) = architect(&mut h);
    h.add_by(under(top, "its own", "plain"), &by);
    let (a, _) = h.add(under(top, "a", "plain"));
    let overseer = Actor::Session("overseer".to_string());
    let (b, _) = h.add_by(under(top, "b", "plain"), &overseer);
    h.add(root("two"));
    let added = [
        format!("{a} \"a\" was added by the owner."),
        format!("{b} \"b\" was added by the session overseer."),
    ];
    assert_eq!(entries(&h, ours, "happened"), added);
    h.restart();
    h.outside("main", "Main is at 2.");
    assert_eq!(entries(&h, ours, "happened"), added);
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
// the architect is told of each cancel once, and of nothing between them.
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
            to: work::talk::Who::Architect,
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
    h.changes_by(vec![(a, Asked::Reopen)], "It is needed after all.", &Actor::Owner);
    assert_eq!(told(&h, ours), std::slice::from_ref(&first), "a reopening is no entry");
    h.changes_by(vec![(a, Asked::Cancel)], "Not needed again.", &Actor::Owner);
    let second = cancelled(a, "a", "the owner", "Not needed again.");
    assert_eq!(told(&h, ours), [first, second]);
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

// A work of the project reaches the limit of its returns, where its run waits for the owner to let it go on: the
// architect is told once, naming the item and the cell, and not again while the work waits or as it goes on. Fails
// where the stop is not told, or is told again at another call.
#[test]
fn a_work_that_reaches_a_limit_tells_the_architect_once() {
    let mut h = harness(SLOTS);
    let (top, ours, by) = architect(&mut h);
    let (a, wa) = h.add_by(under(top, "a", "plain"), &by);
    h.on(wa, wrote("request", Outsider::Person, None));
    h.open(a);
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
    h.open(a);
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

fn project_architect(watches_waits: bool) -> flow::Compiled {
    architect_flow(watches_waits, None)
}

/// The architect's flow of the repository, with the flow's limit of calls it writes, or this one.
fn architect_flow(watches_waits: bool, calls: Option<u32>) -> flow::Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/architect");
    let mut source = flow::read(&dir).expect("the architect's flow is read");
    if let Some(calls) = calls {
        assert!(source.flow.contains("calls = 40"), "the flow writes its limit of calls");
        source.flow = source.flow.replace("calls = 40", &format!("calls = {calls}"));
    }
    if !watches_waits {
        source.flow = source.flow.replace(", \"owner_waits\"", "");
        source.flow.push_str("\n# Before the owner wait watch.\n");
        let k1 = source.cells.get_mut("K1").expect("K1 has a file");
        *k1 = k1.replace(", \"owner_waits\"", "");
        *k1 = k1
            .lines()
            .filter(|line| !line.starts_with("owner_waits = "))
            .collect::<Vec<_>>()
            .join("\n");
    }
    compile_architect(&source)
}

/// The architect's flow as this source of it says, compiled against what the engine has for it.
fn compile_architect(source: &Source) -> flow::Compiled {
    let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
    let has = flow::Has {
        sources: names(&[
            "answer",
            "answering",
            "architects",
            "happened",
            "main",
            "owner_waits",
            "session",
            "start",
            "running",
            "talks",
            "tree",
            "conversation",
            "words",
        ]),
        acts: names(&["place", "adopt"]),
        tools: names(&["act", "item_text", "look", "query", "version", "conversation"]),
        texts: driver::texts(),
        ..Default::default()
    };
    compile(source, &has).expect("the architect's flow compiles")
}

fn with_project_architect() -> (H, ItemNumber, WorkNumber) {
    let mut h = H::with_slots(
        vec![project_architect(true), asking(), plain(), short(), judged()],
        SLOTS,
    );
    let (top, ours) = start_architect(&mut h);
    (h, top, ours)
}

fn start_architect(h: &mut H) -> (ItemNumber, WorkNumber) {
    let (top, ours) = h.add(NewItem {
        root: true,
        ..new_item("the architect", &[], "architect")
    });
    h.let_on(ours);
    h.hands_in(ours, &[("place", None)]);
    h.hands_in(ours, &[]);
    (top, ours)
}

fn ask_the_owner(h: &mut H, top: ItemNumber) -> (ItemNumber, Vec<Todo>) {
    let (item, work) = h.add(under(top, "a work that asks", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", true)];
    let todos = h.returns(work, came);

    assert!(matches!(h.decision(work), Decision::Wait { on, .. }
        if on.iter().any(|wait| matches!(wait, Waited::Answer { question } if question == "scope"))));
    (item, todos)
}

fn architect_input(h: &H, work: WorkNumber, name: &str) -> String {
    architect_input_of(h, work, "K1", name)
}

/// What the round under way of this cell of the architect was given of the block of this name.
fn architect_input_of(h: &H, work: WorkNumber, of: &str, name: &str) -> String {
    let (run, cell, _, _) = h.round(work);
    assert_eq!(cell, of);
    let kept = h.d().work(work).expect("the architect's work");
    let started = kept.work.records.started_of(run).expect("the run's start");
    let block = block(name);
    let version = started
        .basis
        .get(&block)
        .copied()
        .flatten()
        .unwrap_or_else(|| panic!("{of} was given no {name}"));
    kept.work.contents[&(block, version)]
        .read()
        .expect("the text is held")
        .to_string()
}

fn was_told_wait(h: &H, ours: WorkNumber, item: ItemNumber, detail: &str) {
    let input = architect_input(h, ours, "owner_waits");
    assert!(
        input.contains(&item.to_string()) && input.contains(detail),
        "K1 was given {input:?}"
    );
}

pub(super) fn waits_on_owner(h: &H, work: WorkNumber) -> Vec<driver::owner::Waiting> {
    let driver = h.d();
    let at = driver.at_once();
    let view = driver.view_at(work, &at).expect("the work is shown");
    driver.waits_on_owner_at(work, &view, driver.held_at(work, &at), &at)
}

// The question wakes the architect on the same step, with the question in its input.
#[test]
fn a_question_that_stops_a_work_runs_the_architect_without_gathering() {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, todos) = ask_the_owner(&mut h, top);
    assert_eq!(rounds(&todos), [(ours, "K1".to_string(), 1)]);
    was_told_wait(&h, ours, item, "scope");
}

// Answering one of a work's two questions runs the cell that asked, and the work waits for no one while it runs. The
// other question stands again once the cell has run, with the same wait and no second notice. A check during the
// round confirms the answer and says the other wait cannot yet be checked. A fresh version of the answered question
// is handed on under its own reference, as in decision question-handoffs-follow-the-question-version.
fn check_wait_that_stands_again(reask_scope: bool) {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (_, work) = h.add(under(top, "Two decisions for the owner", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", true), question("timing", true)];
    assert_eq!(rounds(&h.returns(work, came)), [(ours, "K1".to_string(), 1)]);
    let notices = entries(&h, ours, "owner_waits");
    assert_eq!(notices.len(), 2);
    let reference = |question: &str| {
        notices
            .iter()
            .find(|notice| notice.contains(&format!("{question}:")))
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .to_string()
    };
    let (scope, timing) = (reference("scope"), reference("timing"));
    let call = architect_calls(&mut h, ours, vec![tool("look")])[0];
    let status = |h: &H, reference: &str| {
        h.d()
            .check_owner_wait(ours, Some(call), reference, &Default::default())
            .status
    };
    assert!(matches!(status(&h, &timing), driver::OwnerWaitStatus::Waiting(_)));

    let version = waits_on_owner(&h, work)
        .into_iter()
        .find_map(|wait| match wait.ends {
            driver::owner::Ends::Answer {
                question,
                version: Some(version),
            } if question == "scope" => Some(version),
            _ => None,
        })
        .expect("the scope question waits");
    let todos = h.on(
        work,
        Event::Answer {
            question: "scope".to_string(),
            version,
            option: 1,
            why: None,
        },
    );
    assert_eq!(rounds(&todos), [(work, "write".to_string(), 1)]);
    assert!(
        waits_on_owner(&h, work).is_empty(),
        "the work runs a cell and waits for no one"
    );
    assert!(matches!(status(&h, &scope), driver::OwnerWaitStatus::Gone(proof) if proof.reference == scope));
    assert!(matches!(
        status(&h, &timing),
        driver::OwnerWaitStatus::Undetermined(driver::UncheckedWait::NoEvidence)
    ));

    let mut came = hands_in(&[]);
    if reask_scope {
        came.said.questions = vec![question("scope", true)];
    }
    h.returns(work, came);
    assert_eq!(waits_on_owner(&h, work).len(), 1 + usize::from(reask_scope));
    assert!(matches!(status(&h, &scope), driver::OwnerWaitStatus::Gone(_)));
    assert!(matches!(status(&h, &timing), driver::OwnerWaitStatus::Waiting(_)));
    let current = entries(&h, ours, "owner_waits");
    if !reask_scope {
        assert_eq!(current, notices, "the question that stands again is not told again");
        return;
    }
    assert_eq!(current.len(), 3, "only the fresh version is told: {current:?}");
    assert_eq!(&current[..2], &notices);
    let fresh = current[2].lines().next().unwrap();
    let kept = h.d().work(work).unwrap();
    let latest = kept.work.records.questions.last().unwrap();
    assert_eq!(latest.name, "scope");
    assert_eq!(fresh, format!("{}/question/{}", kept.item.number, latest.at.0));
    assert_ne!(fresh, scope);
}

#[test]
fn a_wait_that_stands_again_once_its_cell_has_run_is_not_told_again() {
    check_wait_that_stands_again(false);
}

#[test]
fn a_fresh_question_version_is_told_alongside_a_wait_that_stands_again() {
    check_wait_that_stands_again(true);
}

// The limit of the architect's flow is one run that asks for calls and deals with nothing, as no history draws another.
// Two works ask the owner a question while the architect is not to answer, and it is told both at once when it may. It
// answers each in a call of its own: each answer is progress, so it goes on to the next one, one more answer than the
// limit allows without progress, and hands in the batch at the end. Fails where it is held at its limit after the first
// or the second answer, or cannot hand in.
#[test]
fn successful_batches_let_the_architect_clear_two_waits_at_a_call_limit_of_one() {
    let mut h = H::with_slots(vec![architect_flow(true, Some(1)), asking()], SLOTS);
    // The calls that start the architect, add the works, let them ask and switch the answers on are checked after each
    // by other tests of this module, and the check of the first call after them holds all the store has: this test is
    // of what follows.
    h.checking = false;
    let (top, ours) = start_architect(&mut h);
    let mut waiting = Vec::new();
    for title in ["the first question", "the second question"] {
        let (item, work) = h.add(under(top, title, "asking"));
        h.let_on(work);
        let mut came = hands_in(&[("text", None)]);
        came.said.questions = vec![question("scope", true)];
        assert!(h.returns(work, came).is_empty());
        waiting.push(item);
    }
    assert_eq!(rounds(&h.set_architect_answers(true)), [(ours, "K1".to_string(), 1)]);
    h.checking = true;
    assert_eq!(entries(&h, ours, "owner_waits").len(), 2);
    was_told_wait(&h, ours, waiting[1], "scope");

    for &item in &waiting {
        let act = asks_a_batch(&mut h, ours);
        let acted = h.act_batch(ours, act, "The recommended option works.", vec![scope_answer(&h, item)]);
        assert!(acted.made(), "{acted:?}");
        assert!(
            (h.d().pending().iter()).any(|todo| todo.work == ours && matches!(&todo.effect, Effect::Round { .. })),
            "K1 must continue after answering {item}, but it is {:?}",
            h.decision(ours)
        );
    }
    assert!(h.hands_in(ours, &[]).is_empty());
}

// Batches that clear no wait still hold the architect at its limit, here the flow's of two runs in a row that ask for
// calls and deal with nothing, as no history draws another. Fails where progress that was never made lets it go on.
#[test]
fn batches_that_clear_no_wait_still_hold_the_architect_at_its_limit() {
    let mut h = H::with_slots(vec![architect_flow(true, Some(2)), asking()], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, _) = ask_the_owner(&mut h, top);
    was_told_wait(&h, ours, item, "scope");
    for _ in 0..2 {
        let call = asks_a_batch(&mut h, ours);
        assert!(h.act_batch(ours, call, "Check what can be done.", vec![]).made());
    }
    assert!(matches!(h.decision(ours), Decision::Wait { on, .. }
        if on.contains(&Waited::Calls { runs: 2 })));
}

const WORDS: &str = "Only you can decide when this work starts.";

/// The architect, and a work of its project that asks three questions of the owner, `scope` and `timing` of which only
/// the owner answers: the architect has been told of each. The work, its item and the architect's work are given.
fn three_questions_asked() -> (H, WorkNumber, ItemNumber, WorkNumber) {
    three_questions_asked_in(project_architect(true))
}

/// As [`three_questions_asked`], the architect's flow being this one.
fn three_questions_asked_in(architect: flow::Compiled) -> (H, WorkNumber, ItemNumber, WorkNumber) {
    let mut reserved = asking();
    reserved.owner_only_questions = vec!["scope".to_string(), "timing".to_string()];
    let mut h = H::with_slots(vec![architect, reserved], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "Three decisions for the owner", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![
        question("scope", true),
        question("timing", true),
        question("other", true),
    ];
    h.returns(work, came);
    (h, ours, item, work)
}

/// The first line of the entry that told the architect of the wait for the answer to this question.
fn reference_of(h: &H, ours: WorkNumber, question: &str) -> String {
    let notices = entries(h, ours, "owner_waits");
    let notice = (notices.iter())
        .find(|notice| notice.contains(&format!("waits on the owner. {question}: ")))
        .expect("the architect was told of the wait");
    notice.lines().next().expect("an entry has a first line").to_string()
}

/// The number of the latest version of the question the work asks.
fn version_of(h: &H, work: WorkNumber, name: &str) -> u64 {
    waits_on_owner(h, work)
        .into_iter()
        .find_map(|wait| match wait.ends {
            driver::owner::Ends::Answer {
                question,
                version: Some(version),
            } if name == question => Some(version),
            _ => None,
        })
        .expect("the question waits")
}

fn talk_about(item: ItemNumber, text: &str, wait: Option<String>) -> BatchAct {
    BatchAct::Talk {
        to: work::talk::Who::Owner,
        item: Named::Item(item),
        after: 0,
        text: text.to_string(),
        wait,
    }
}

fn remark_on(item: ItemNumber, question: &str, version: u64, text: &str) -> BatchAct {
    BatchAct::Remark {
        reservation: None,
        awaits: None,
        item: Named::Item(item),
        question: question.to_string(),
        version,
        text: text.to_string(),
    }
}

/// The architect asks for a call and makes this batch of it: whether the batch is made.
fn one_batch(h: &mut H, ours: WorkNumber, why: &str, acts: Vec<BatchAct>) -> bool {
    let call = asks_a_batch(h, ours);
    h.act_batch(ours, call, why, acts).made()
}

/// How many runs each row of the architect's runs that ask for calls and deal with nothing had, once it ended.
fn rows(h: &H, ours: WorkNumber) -> Vec<u32> {
    call_samples(h, ours).into_iter().map(|(_, runs)| runs).collect()
}

// A batch that explains no wait delivered to the architect is no progress: a talk that names no wait, a talk that names
// the reference of no delivered wait, an answer to a question only the owner answers, and a remark on a version that is
// not the question's latest, the last two refused. Each is one run that asked for calls and dealt with nothing, so that
// the row they make is four. Fails where one of them ends it.
#[test]
fn a_batch_that_explains_no_delivered_wait_is_no_progress() {
    let (mut h, ours, item, work) = three_questions_asked();
    let scope = reference_of(&h, ours, "scope");
    assert!(one_batch(
        &mut h,
        ours,
        "Talk about the work.",
        vec![talk_about(item, WORDS, None)]
    ));
    let answer = BatchAct::Answer {
        item: Named::Item(item),
        question: "scope".to_string(),
        version: version_of(&h, work, "scope"),
        option: 1,
    };
    assert!(!one_batch(&mut h, ours, "Try to answer.", vec![answer]));
    let other = Some(format!("{scope}/other"));
    assert!(one_batch(
        &mut h,
        ours,
        "Name no wait.",
        vec![talk_about(item, WORDS, other)]
    ));
    let version = version_of(&h, work, "scope");
    let old = remark_on(item, "scope", version + 1, "Only you can approve the scope.");
    assert!(!one_batch(&mut h, ours, "Explain another version.", vec![old]));
    assert!(call_samples(&h, ours).is_empty());
    h.hands_in(ours, &[]);
    assert_eq!(rows(&h, ours), [4]);
}

// A batch that changes nothing, a message that says nothing, which is refused, and a note on a question the architect
// may answer itself, by its version or by a talk that names its wait, are no progress either: only the explanation of a
// wait that the owner alone can clear is. The row they make is four. Fails where one of them ends it.
#[test]
fn a_batch_that_changes_no_wait_or_explains_one_the_architect_may_answer_is_no_progress() {
    let (mut h, ours, item, work) = three_questions_asked();
    let timing = reference_of(&h, ours, "timing");
    let other = reference_of(&h, ours, "other");
    assert!(one_batch(&mut h, ours, "Nothing to do yet.", vec![]));
    assert!(!one_batch(
        &mut h,
        ours,
        "Say nothing.",
        vec![talk_about(item, " ", Some(timing))]
    ));
    let remark = remark_on(
        item,
        "other",
        version_of(&h, work, "other"),
        "Only you can approve this.",
    );
    assert!(one_batch(
        &mut h,
        ours,
        "Explain what the architect may answer.",
        vec![remark]
    ));
    let talk = talk_about(item, WORDS, Some(other));
    assert!(one_batch(
        &mut h,
        ours,
        "Link what the architect may answer.",
        vec![talk]
    ));
    assert!(call_samples(&h, ours).is_empty());
    h.hands_in(ours, &[]);
    assert_eq!(rows(&h, ours), [4]);
}

// The explanation of a wait that only the owner can clear, in a remark on its question at its version or in a talk that
// names its reference, is progress once for each wait: the same again is not, and the wait stays the owner's. Fails
// where an explanation is not counted, is counted twice, or clears the wait.
#[test]
fn the_exact_explanation_of_a_reserved_wait_is_progress_once() {
    let (mut h, ours, item, work) = three_questions_asked();
    let timing = reference_of(&h, ours, "timing");
    let remark = remark_on(
        item,
        "scope",
        version_of(&h, work, "scope"),
        "Only you can approve the scope.",
    );
    assert!(one_batch(
        &mut h,
        ours,
        "Explain the scope decision.",
        vec![remark.clone()]
    ));
    assert!(one_batch(&mut h, ours, "Repeat the explanation.", vec![remark]));
    let talk = talk_about(item, WORDS, Some(timing));
    assert!(one_batch(
        &mut h,
        ours,
        "Explain the timing decision.",
        vec![talk.clone()]
    ));
    assert!(one_batch(&mut h, ours, "Repeat the explanation.", vec![talk]));
    h.hands_in(ours, &[]);
    assert_eq!(rows(&h, ours), [1, 1]);
    assert_eq!(waits_on_owner(&h, work).len(), 3);
}

#[test]
fn verified_progress_ends_the_streak_at_the_last_result() {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, _) = ask_the_owner(&mut h, top);

    let [look] = architect_calls(&mut h, ours, vec![tool("look")]).try_into().unwrap();
    h.answer(ours, look);
    assert!(call_samples(&h, ours).is_empty());

    let [act, look] = architect_calls(&mut h, ours, vec![tool("act"), tool("look")])
        .try_into()
        .unwrap();
    let batched = h.act_batch(ours, act, "Answer the current question.", vec![scope_answer(&h, item)]);
    assert!(batched.made(), "{batched:?}");
    assert!(call_samples(&h, ours).is_empty(), "one result is still outstanding");
    h.answer(ours, look);
    let records = &h.d().work(ours).unwrap().work.records;
    let completed = records.done.last().unwrap().at;
    assert!(decide::streaks(&records.before(completed)).is_empty());
    assert_eq!(call_samples(&h, ours), [(completed, 1)]);
    assert_eq!(
        decide::streaks(records)
            .iter()
            .map(|s| (s.at, s.runs))
            .collect::<Vec<_>>(),
        [(completed, 1)]
    );
    h.restart();
    assert_eq!(call_samples(&h, ours), [(completed, 1)]);
}

#[test]
fn progress_from_a_committed_answer_waits_through_restart_for_the_close_result() {
    let (mut h, top, ours) = with_project_architect();
    // The calls up to the architect's batch are checked after each by other tests of this module, and the check of the
    // batch holds all the store has: this test is of the batch and what follows.
    h.checking = false;
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, _) = ask_the_owner(&mut h, top);
    let [look] = architect_calls(&mut h, ours, vec![tool("look")]).try_into().unwrap();
    h.answer(ours, look);
    h.checking = true;
    let call = asks_a_batch(&mut h, ours);
    let answer = scope_answer(&h, item);
    let close = BatchAct::ClosePull {
        pull: 12,
        said: "Closed: replaced.".to_string(),
    };
    let batched = h.act_batch(
        ours,
        call,
        "Unblock the work and close the old pull request.",
        vec![answer, close],
    );
    assert!(batched.closing);
    assert!(waits_on_owner(&h, h.d().works().find(|w| w.head.item == item).unwrap().head.number).is_empty());
    assert!(call_samples(&h, ours).is_empty());
    h.restart();
    assert!(call_samples(&h, ours).is_empty());
    let [pending]: [store::PullClosing; 1] = h.d().pull_closings().unwrap().try_into().unwrap();
    assert_eq!((pending.work, pending.call, pending.progress.len()), (ours, call, 1));
    let verified = || Event::Verified {
        halt: call,
        result: "The host could not close the pull request.".to_string(),
        waits: pending.progress.clone(),
        brought: false,
    };
    let disposed = |h: &H| {
        (h.d().work(ours).unwrap().work.records.call_progress.iter())
            .filter(|entry| matches!(entry.evidence, decide::records::CallEvidence::Disposed { .. }))
            .count()
    };
    assert_eq!(disposed(&h), 0);
    h.on(ours, verified());
    assert!(h.d().pull_closings().unwrap().is_empty());
    assert_eq!(disposed(&h), 1);
    let samples = call_samples(&h, ours);
    assert_eq!(samples.len(), 1);
    assert_eq!(samples[0].1, 1);
    // The host's second answer for the same call is refused, and nothing of it is kept.
    let again = h.refused(|driver, now| driver.happened(now, ours, verified()).map(drop));
    assert!(matches!(refusal(again), engine::Refused::AlreadyDone(halt) if halt == call));
    assert_eq!(disposed(&h), 1);
    assert_eq!(call_samples(&h, ours), samples);
    h.restart();
    assert!(h.d().pull_closings().unwrap().is_empty());
    assert_eq!(disposed(&h), 1);
    assert_eq!(call_samples(&h, ours), samples);
}

fn scope_answer(h: &H, item: ItemNumber) -> BatchAct {
    let work = h.d().works().find(|w| w.head.item == item).unwrap().head.number;
    let [wait]: [driver::owner::Waiting; 1] = waits_on_owner(h, work).try_into().unwrap();
    let driver::owner::Ends::Answer {
        question,
        version: Some(version),
    } = wait.ends
    else {
        panic!("expected a blocking question")
    };
    BatchAct::Answer {
        item: Named::Item(item),
        version,
        question,
        option: 1,
    }
}

fn architect_calls(h: &mut H, work: WorkNumber, asks: Vec<engine::Ask>) -> Vec<HaltId> {
    h.returns(work, Came::asks(asks))
        .into_iter()
        .filter_map(|todo| match todo.effect {
            Effect::Halt { halt, .. } if todo.work == work => Some(halt),
            _ => None,
        })
        .collect()
}

fn call_samples(h: &H, work: WorkNumber) -> Vec<(decide::Seq, u32)> {
    h.d()
        .tally(work)
        .unwrap()
        .streaks()
        .iter()
        .map(|s| (s.at, s.runs))
        .collect()
}

#[test]
fn a_wait_and_an_observation_from_the_same_return_reach_the_same_architect_run() {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "a work with a question and an observation", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", true)];
    came.said.observations = vec!["There is no test for the file format.".into()];
    let todos = h.returns(work, came);

    assert_eq!(rounds(&todos), [(ours, "K1".to_string(), 1)]);
    was_told_wait(&h, ours, item, "scope");
    assert!(architect_input(&h, ours, "happened").contains("There is no test for the file format."));
}

#[test]
fn a_report_repeated_in_the_same_run_reaches_the_architect_once() {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (_, work) = h.add(under(top, "a work that repeats a report", "asking"));
    h.let_on(work);
    let (run, _, _, _) = h.round(work);
    let repeated = "There is no test for the file format.";
    let new = "The reader also accepts a truncated file.";

    let mut sent_back = writes_unasked("text");
    sent_back.said.observations = vec![repeated.into()];
    assert_eq!(rounds(&h.returns(work, sent_back)), [(work, "write".to_string(), 2)]);

    let mut taken = hands_in(&[("text", None)]);
    taken.said.observations = vec![repeated.into(), new.into()];
    taken.said.questions = vec![question("scope", true)];
    assert_eq!(rounds(&h.returns(work, taken)), [(ours, "K1".to_string(), 1)]);

    let held = h.d().work(work).expect("the reporting work");
    for (round, reports) in [(1, vec![repeated]), (2, vec![repeated, new])] {
        let work::Back::Returned { said, .. } = &*held.work.back[&(run, round)] else {
            panic!("round {round} did not keep its return");
        };
        assert_eq!(
            said.observations.iter().map(AsRef::as_ref).collect::<Vec<&str>>(),
            reports
        );
    }
    let entries = told(&h, ours);
    for report in [repeated, new] {
        assert_eq!(
            entries.iter().filter(|entry| entry.contains(report)).count(),
            1,
            "the architect's record was {entries:?}"
        );
    }
}

#[test]
fn a_report_repeated_in_a_later_run_reaches_the_architect_once_per_work() {
    let (mut h, top, ours) = with_project_architect();
    let report = "The reader accepts a truncated file.";
    for title in ["the first reporter", "the second reporter"] {
        let (item, work) = h.add(requested(top, title, "judged"));
        let (writer, _, _, _) = h.round(work);
        let mut draft = hands_in(&[("text", None)]);
        draft.said.observations = vec![report.into()];
        h.returns(work, draft);
        let (judge, cell, _, _) = h.round(work);
        assert_eq!(cell, "judge");
        assert_ne!(judge, writer);
        let mut verdict = hands_in(&[("opinions", None), ("verdict", Some("yes"))]);
        verdict.said.observations = vec![report.into()];
        h.returns(work, verdict);
        let entries = told(&h, ours);
        let first = format!(r#"write of {item} "{title}" reported an observation: {report}"#);
        let reported: Vec<_> = entries
            .iter()
            .filter(|entry| entry.contains(title) && entry.ends_with(report))
            .collect();
        assert_eq!(reported, [&first]);
    }
}

#[test]
fn a_work_with_old_duplicate_rows_tells_its_architect_only_the_new_report_after_restart() {
    let (mut h, top, ours) = with_project_architect();
    let title = "a work with old observations";
    let (item, work) = h.add(requested(top, title, "judged"));
    let (writer, _, _, _) = h.round(work);
    let repeated = "The reader accepts a truncated file.";
    let new = "The reader drops the last record.";
    let mut draft = hands_in(&[("text", None)]);
    draft.said.observations = vec![repeated.into(), repeated.into()];
    h.returns(work, draft);

    // An older installation would have registered both positions in the raw return.
    Connection::open(&h.db.path)
        .expect("the database opens")
        .execute(
            "INSERT INTO observations (work, run, round, n, text) VALUES (?1, ?2, 1, 2, ?3)
             ON CONFLICT (work, run, round, n) DO NOTHING",
            (work.0, writer.0, repeated),
        )
        .expect("the old duplicate row is present");
    let reports = |h: &H| {
        told(h, ours)
            .into_iter()
            .filter(|entry| entry.contains(title) && (entry.ends_with(repeated) || entry.ends_with(new)))
            .collect::<Vec<_>>()
    };
    let before = reports(&h);
    assert!(!before.is_empty());
    h.restart();
    assert_eq!(reports(&h), before);
    let (_, cell, _, _) = h.round(work);
    assert_eq!(cell, "judge");
    let mut verdict = hands_in(&[("opinions", None), ("verdict", Some("yes"))]);
    verdict.said.observations = vec![repeated.into(), new.into()];
    h.returns(work, verdict);

    let mut expected = before;
    expected.push(format!(r#"judge of {item} "{title}" reported an observation: {new}"#));
    assert_eq!(reports(&h), expected);
}

#[test]
fn a_failed_release_after_the_merge_runs_the_architect_without_gathering() {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "a work with a locked tree", "plain"));
    h.let_on(work);
    h.hands_in(work, &[("text", None)]);
    h.hands_in(work, &[("merged", None)]);
    assert_eq!(h.decision(work), Decision::Ended(End::Merged));

    let todos = h.on(
        work,
        Event::NotReleased {
            why: "the worktree is locked".to_string(),
        },
    );
    assert!(
        waits_on_owner(&h, work)
            .iter()
            .any(|wait| wait.ends == driver::owner::Ends::Resume)
    );
    assert_eq!(rounds(&todos), [(ours, "K1".to_string(), 1)]);
    was_told_wait(&h, ours, item, "worktree is locked");

    h.hands_in(ours, &[]);
    h.set_architect_answers(false);
    h.hands_in(ours, &[]);
    h.set_architect_answers(true);
    was_told_wait(&h, ours, item, "worktree is locked");
    assert_eq!(entries(&h, ours, "owner_waits").len(), 2);
}

#[test]
fn a_run_at_its_return_limit_runs_the_architect_without_gathering() {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (dependency, _) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("a dependency", &[], "plain")
    });
    let (item, work) = h.add(under(top, "a run at its limit", "short"));
    h.on(work, wrote("request", Outsider::Person, None));
    h.let_on(work);
    let limit = h.at_limit(work);
    assert!(
        waits_on_owner(&h, work)
            .iter()
            .any(|wait| wait.ends == driver::owner::Ends::GoOn { halt: limit })
    );
    was_told_wait(&h, ours, item, "limit");

    let (changed, _) = h.change(item, store::ItemChange::DependsOn(dependency));
    assert!(changed);
    assert_eq!(h.d().items_waited_for(work), [dependency]);
    assert_eq!(waits_on_owner(&h, work).len(), 1);
    let todos = h.returns(
        ours,
        Came::asks(vec![engine::Ask::Tool {
            name: "act".to_string(),
            input: r#"{"why":"The dependency is still open.","acts":[]}"#.to_string(),
        }]),
    );
    let call = todos
        .iter()
        .find_map(|todo| match &todo.effect {
            Effect::Halt { halt, .. } if todo.work == ours => Some(*halt),
            _ => None,
        })
        .expect("the architect asked to act");
    let acted = h.act_batch(
        ours,
        call,
        "It can go on when the dependency ends.",
        vec![BatchAct::GoOn {
            item: Named::Item(item),
        }],
    );
    assert!(acted.made(), "{acted:?}");
    let reference = format!("{item}/run-limit/{}", limit.0);
    let checked = h
        .d()
        .check_owner_wait(ours, Some(call), &reference, &Default::default());
    assert!(matches!(checked.status, driver::OwnerWaitStatus::Gone(proof) if proof.reference == reference));
    assert_eq!(waits_on_owner(&h, work), []);
    assert_eq!(h.d().items_waited_for(work), [dependency]);
    assert_eq!(h.dependencies(work).as_deref(), Some("waiting"));
    assert!(!h.d().pending().iter().any(|todo| todo.work == work));
}

#[test]
fn consecutive_send_backs_wake_the_architect_without_gathering() {
    let (mut h, top, ours) = with_project_architect();
    let (item, work) = h.add(requested(top, "a cell sent back by its judge", "judged"));
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let mut todos = Vec::new();
    for attempt in 1..=3 {
        assert_eq!(
            rounds(&h.returns(
                work,
                Came::hands_in(vec![Handed {
                    content: format!("Draft {attempt}"),
                    ..handed("text", None)
                }])
            )),
            [(work, "judge".to_string(), 1)]
        );
        assert!(
            h.d().pending().iter().all(|todo| todo.work != ours),
            "the architect is idle before judge return {attempt}"
        );
        todos = h.returns(
            work,
            Came::hands_in(vec![Handed {
                content: format!("Send back draft {attempt}"),
                ..handed("opinions", None)
            }]),
        );
        if attempt < 3 {
            assert_eq!(rounds(&todos), [(work, "write".to_string(), 1)]);
        }
    }
    assert_eq!(
        h.decision(work),
        Decision::Wait {
            at: "write".into(),
            on: vec![Waited::Limit {
                runs: 3,
                by: "judge".into()
            }],
        }
    );
    assert!(
        waits_on_owner(&h, work)
            .iter()
            .any(|wait| { wait.ends == driver::owner::Ends::LetGo { cell: "write".into() } })
    );
    assert_eq!(
        entries(&h, ours, "owner_waits").len(),
        1,
        "the send-back adds one immediate notice. Ordinary notices: {:?}",
        told(&h, ours)
    );
    assert_eq!(rounds(&todos), [(ours, "K1".to_string(), 1)]);
    was_told_wait(&h, ours, item, "sent the cell back");
    h.hands_in(ours, &[]);
    assert_eq!(entries(&h, ours, "owner_waits").len(), 1);
    assert!(h.d().pending().iter().all(|todo| todo.work != ours));
}

// A reference to the rewrite's limit predates a release of the original writer, which does not release the rewrite.
#[test]
fn a_cell_limit_is_cleared_by_its_own_release_after_another_cells_release() {
    let mut h = H::with(vec![
        project_architect(true),
        plain(),
        super::acting::two_limited_writers(),
    ]);
    // The send-back tests compare the store during setup. This test checks the two releases and their records.
    h.checking = false;
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "Two limited writers", "two_writers"));
    h.let_on(work);
    for _ in 0..2 {
        h.hands_in(work, &[("text", None)]);
        h.hands_in(work, &[("opinions", None)]);
    }
    // The architect finishes handling the first notice. A different cell then reaches its own limit.
    h.hands_in(ours, &[]);
    h.on(work, wrote("revise", Outsider::Person, Some("yes")));
    for _ in 0..2 {
        h.hands_in(work, &[("revision", None)]);
        h.hands_in(work, &[("revision_opinions", None)]);
    }
    let reference = format!("{item}/cell-limit/rewrite/0");
    let call = architect_calls(&mut h, ours, vec![tool("look")])[0];
    let status = |h: &H| {
        h.d()
            .check_owner_wait(ours, Some(call), &reference, &Default::default())
            .status
    };
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Waiting(_)));

    h.checking = true;
    // The item is put on hold, so that no round of the work begins as a cell is let go: each wait stands as the walk
    // says it.
    let hold = store::ItemChange::Hold(Some("Held while its limits are looked at.".to_string()));
    assert!(h.change(item, hold).0);
    h.on(work, wrote("revise", Outsider::Person, Some("no")));
    h.on(work, Event::LetGo { cell: "write".into() });
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Undetermined(_)));

    h.on(work, wrote("revise", Outsider::Person, Some("yes")));
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Waiting(_)));
    h.on(work, Event::LetGo { cell: "rewrite".into() });
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Gone(proof) if proof.reference == reference));
}

// A cell whose last three returns each asked for no call and left the same version of what runs it undealt with, with
// nothing new coming to it, is held: the work waits for the owner at it, the architect is told of the wait once, and its
// `go_on` of the work lets the cell go on. Fails where the wait is not the owner's, is told again, or is not let go on.
#[test]
fn a_cell_that_left_the_same_version_three_times_in_a_row_wakes_the_architect_once_and_the_architect_lets_it_go_on() {
    let (mut h, top, ours) = with_project_architect();
    let (item, work) = h.add(under(top, "a cell that leaves what runs it", "judged"));
    h.on(work, wrote("request", Outsider::Person, None));
    h.let_on(work);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    // While the first round is under way the owner's opinion is written and the request is written again. The cell is
    // entered next for both and deals with the request alone, leaving the opinion; it is then entered for the opinion
    // alone, asks for a call there, and is entered for the result and a request written meanwhile, again leaving it.
    h.on(work, wrote("opinions", Outsider::Person, None));
    h.on(work, wrote("request", Outsider::Person, None));
    h.returns(work, Came::hands_in(Vec::new()));
    let deals_with_the_request = || Came::works(vec![BlockId::from("request")], Vec::new());
    for _ in 0..2 {
        h.returns(work, deals_with_the_request());
        let todos = h.returns(work, Came::asks(vec![tool("test")]));
        let call = (todos.iter())
            .find_map(|todo| match &todo.effect {
                Effect::Halt { halt, .. } => Some(*halt),
                _ => None,
            })
            .expect("the tool is called");
        h.on(work, wrote("request", Outsider::Person, None));
        h.on(
            work,
            Event::Done {
                halt: call,
                result: "result".to_string(),
            },
        );
    }
    let todos = h.returns(work, deals_with_the_request());
    assert_eq!(
        h.decision(work),
        Decision::Wait {
            at: "write".into(),
            on: vec![Waited::Left {
                runs: 3,
                blocks: vec![BlockId::from("opinions")]
            }],
        }
    );
    assert!(
        waits_on_owner(&h, work)
            .iter()
            .any(|wait| wait.ends == driver::owner::Ends::LetGo { cell: "write".into() })
    );
    assert!(
        rounds(&todos).contains(&(ours, "K1".to_string(), 1)),
        "the architect is woken: {todos:?}"
    );
    was_told_wait(&h, ours, item, "undealt with");
    let told_of_it = |h: &H| {
        (entries(h, ours, "owner_waits").iter())
            .filter(|entry| entry.contains("undealt with"))
            .count()
    };
    assert_eq!(told_of_it(&h), 1);
    // Its round asks for a batch that lets the work go on: the cell runs again, and the architect is told no more.
    let call = asks_a_batch(&mut h, ours);
    let acted = h.act_batch(
        ours,
        call,
        "Nothing new is coming to it, and it may go on.",
        vec![BatchAct::GoOn {
            item: Named::Item(item),
        }],
    );
    assert!(acted.made(), "{acted:?}");
    assert!(
        (h.d().pending().iter()).any(|todo| todo.work == work && matches!(&todo.effect, Effect::Round { .. })),
        "the cell runs again: {:?}",
        h.decision(work)
    );
    assert_eq!(told_of_it(&h), 1);
}

#[test]
fn an_open_question_wakes_the_architect_when_it_blocks_the_merge() {
    let mut h = H::with_slots(vec![project_architect(true), asking_with_merge_gate(true)], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "a work with a merge gate", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", false)];
    assert_eq!(rounds(&h.returns(work, came)), [(work, "check".to_string(), 1)]);
    assert!(entries(&h, ours, "owner_waits").is_empty());

    let todos = h.hands_in(work, &[("checked", None)]);
    assert_eq!(rounds(&todos), [(ours, "K1".to_string(), 1)]);
    was_told_wait(&h, ours, item, "scope");
}

#[test]
fn an_engine_pause_of_one_work_runs_the_architect_without_gathering() {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "a paused work", "plain"));
    h.on(work, wrote("request", Outsider::Person, None));
    h.let_on(work);
    h.returns(work, Came::asks(vec![tool("ci")]));
    let todos = h.on(
        work,
        Event::Paused {
            by: Pauser::Engine,
            why: Some("The round failed.".to_string()),
            waits_for: Vec::new(),
            batch: None,
        },
    );
    assert!(
        waits_on_owner(&h, work)
            .iter()
            .any(|wait| wait.ends == driver::owner::Ends::Resume)
    );
    assert_eq!(rounds(&todos), [(ours, "K1".to_string(), 1)]);
    was_told_wait(&h, ours, item, "paused");
}

/// A project architect that answers, told of a work the engine paused while its round was under way, as it does when the
/// work's spend passes its budget: the round ends sent back and the pause holds the next one, so that the work goes on
/// once it is let on and waits on the owner for the pause until then. The architect's round for that entry is under way.
/// Gives the project's root, the architect's work, the item and the work.
fn a_pause_holds_a_sent_back_round() -> (H, ItemNumber, WorkNumber, ItemNumber, WorkNumber) {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "a work over its budget", "plain"));
    h.on(work, wrote("request", Outsider::Person, None));
    h.let_on(work);
    h.on(work, engine_pause("It has spent more than its budget."));
    h.returns(work, writes_unasked("text"));
    assert!(
        matches!(h.decision(work), Decision::GoOn { .. }),
        "the sent-back run goes on once the pause is lifted: {:?}",
        h.decision(work)
    );
    assert!(
        waits_on_owner(&h, work)
            .iter()
            .any(|wait| wait.ends == driver::owner::Ends::Resume),
        "the work waits on the owner for the pause"
    );
    (h, top, ours, item, work)
}

/// Whether a round of the work is to be given or is under way.
fn has_a_round(h: &H, work: WorkNumber) -> bool {
    (h.d().pending().iter()).any(|todo| todo.work == work && matches!(todo.effect, Effect::Round { .. }))
}

// The engine pauses a work while its round is under way; the round ends, sent back, and the work's next round is held by
// the pause. The work waits on the owner for the pause from then on, and the architect is told of it once, and is not
// run again for it, whatever else the driver keeps afterwards. Fails where a later call that keeps something tells the
// architect of the same pause again and runs it.
#[test]
fn an_engine_pause_that_holds_a_round_sent_back_tells_the_architect_once() {
    let (mut h, top, ours, item, _) = a_pause_holds_a_sent_back_round();
    let told = entries(&h, ours, "owner_waits");
    assert_eq!(told.len(), 1, "told of the pause: {told:?}");
    was_told_wait(&h, ours, item, "paused");
    h.hands_in(ours, &[]);
    assert!(!has_a_round(&h, ours), "the architect has nothing new to run on");
    h.add(under(top, "one more item", "plain"));
    assert_eq!(
        entries(&h, ours, "owner_waits"),
        told,
        "the pause that stands is not told again by later calls"
    );
    assert!(
        !has_a_round(&h, ours),
        "the pause that stands does not run the architect again"
    );
}

// The check of a wait the architect was given says a pause that holds a sent-back round stands, and that it is gone
// once the work is let on and goes on by itself.
#[test]
fn the_check_of_a_delivered_wait_says_a_pause_that_holds_a_sent_back_round_stands() {
    let (mut h, _, ours, _, work) = a_pause_holds_a_sent_back_round();
    let reference = references_of_all(&h, ours, "owner_waits").remove(0);
    let call = architect_calls(&mut h, ours, vec![tool("look")])[0];
    let status = |h: &H| {
        h.d()
            .check_owner_wait(ours, Some(call), &reference, &Default::default())
            .status
    };
    assert!(
        matches!(status(&h), driver::OwnerWaitStatus::Waiting(_)),
        "the pause holds the work's next round, so the work waits on the owner"
    );
    let resumed_at = h.d().work(work).unwrap().work.records.resumed_at();
    h.on(work, engine_pause("A pause over the first."));
    assert_eq!(h.d().work(work).unwrap().work.records.resumed_at(), resumed_at);
    assert!(
        waits_on_owner(&h, work)
            .iter()
            .any(|wait| wait.why.contains("A pause over the first."))
    );
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Undetermined(_)));

    h.let_on(work);
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Gone(proof) if proof.reference == reference));
    h.on(work, engine_pause("A later pause."));
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Gone(proof) if proof.reference == reference));
}

// A return that names the waits as dealt with while a pause that holds a sent-back round stands, and nothing was done
// about it, is sent back naming the pause. Fails where the return is taken.
#[test]
fn a_return_that_deals_with_a_pause_that_holds_a_sent_back_round_is_sent_back_naming_it() {
    let (mut h, _, ours, _, _) = a_pause_holds_a_sent_back_round();
    let standing = references_of_all(&h, ours, "owner_waits");
    assert_eq!(standing.len(), 1);
    deals_with_everything(&mut h, ours);
    assert!(!was_taken(&h, ours), "the pause stands, so the return is sent back");
    assert_eq!(sent_back_for(&h, ours), standing);
}

// A pause the work gets after it was let on is another occurrence: the architect is told of it, with a reference of its
// own, besides the first. Guards that a wait already told hides no later one.
#[test]
fn a_later_engine_pause_of_the_same_work_is_told_as_a_pause_of_its_own() {
    let (mut h, _, ours, _, work) = a_pause_holds_a_sent_back_round();
    h.let_on(work);
    h.on(work, engine_pause("It has spent more than its budget again."));
    h.returns(work, writes_unasked("text"));
    let references = references_of_all(&h, ours, "owner_waits");
    assert_eq!(references.len(), 2, "told of both pauses: {references:?}");
    assert_ne!(references[0], references[1]);
}

// The engine's pause of a work over its budget is a wait the architect may end with `resume` or leave to the owner for
// a reason. A talk that gives its reference says why it is left: the return that names the waits is taken, and the pause
// still stands among what the work waits on the owner for. Fails where the return is sent back for the pause again and
// again, or where the talk clears the wait.
#[test]
fn a_return_that_deals_with_a_pause_the_architect_left_to_the_owner_and_said_why_is_taken() {
    let (mut h, _, ours, item, work) = a_pause_holds_a_sent_back_round();
    let standing = references_of_all(&h, ours, "owner_waits");
    assert!(one_batch(
        &mut h,
        ours,
        "Say why the owner lifts it.",
        vec![talk_about(item, WORDS, Some(standing[0].clone()))]
    ));
    let call = architect_calls(&mut h, ours, vec![tool("look")])[0];
    let checked = h
        .d()
        .check_owner_wait(ours, Some(call), &standing[0], &Default::default());
    assert!(matches!(checked.status, driver::OwnerWaitStatus::Waiting(_)));
    h.on(
        ours,
        Event::Done {
            halt: call,
            result: "The pause still stands.".to_string(),
        },
    );
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours), "sent back for {:?}", sent_back_for(&h, ours));
    assert!(
        waits_on_owner(&h, work)
            .iter()
            .any(|wait| wait.ends == driver::owner::Ends::Resume),
        "the pause still waits on the owner"
    );
}

// The explanation of a pause the architect leaves to the owner, in a talk that gives its reference, is progress once for
// the wait: the same again is not, and the pause stays the owner's. Fails where the explanation is not counted, is
// counted twice, or clears the wait.
#[test]
fn the_explanation_of_a_pause_left_to_the_owner_is_progress_once() {
    let (mut h, _, ours, item, work) = a_pause_holds_a_sent_back_round();
    let standing = references_of_all(&h, ours, "owner_waits");
    let talk = talk_about(item, WORDS, Some(standing[0].clone()));
    assert!(one_batch(
        &mut h,
        ours,
        "Say why the owner lifts it.",
        vec![talk.clone()]
    ));
    assert!(one_batch(&mut h, ours, "Repeat it.", vec![talk]));
    h.hands_in(ours, &[]);
    assert_eq!(rows(&h, ours), [1]);
    assert!(
        waits_on_owner(&h, work)
            .iter()
            .any(|wait| wait.ends == driver::owner::Ends::Resume)
    );
}

// The same talk, given the reference of another wait, explains nothing of the pause, and a `resume` clears it. Guards
// that the explanation is matched to its wait, and that the wait the architect may end is cleared by the act.
#[test]
fn a_pause_is_explained_only_by_a_talk_that_gives_its_reference_and_cleared_by_resume() {
    let (mut h, _, ours, item, _) = a_pause_holds_a_sent_back_round();
    let standing = references_of_all(&h, ours, "owner_waits");
    let other = Some(format!("{}/other", standing[0]));
    assert!(one_batch(
        &mut h,
        ours,
        "Say it of another.",
        vec![talk_about(item, WORDS, other)]
    ));
    deals_with_everything(&mut h, ours);
    assert_eq!(sent_back_for(&h, ours), standing);
    let resume = BatchAct::Resume {
        item: Named::Item(item),
    };
    assert!(one_batch(&mut h, ours, "More spend is justified.", vec![resume]));
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
}

/// The architect's round under way, told of a work of its project that waits on the owner for a block that people write,
/// on the short flow with this gate: the architect's work, and the item and the work that wait. The request is written,
/// so that only the gate holds the work.
fn a_work_waits_on_a_block_people_write(flow: flow::Compiled) -> (H, WorkNumber, ItemNumber, WorkNumber) {
    let mut h = H::with_slots(vec![project_architect(true), flow, plain()], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "a work that waits on the owner", "short"));
    h.on(work, wrote("request", Outsider::Person, None));
    h.let_on(work);
    assert_eq!(references_of_all(&h, ours, "owner_waits").len(), 1, "told of the wait");
    (h, ours, item, work)
}

/// Whether the work waits on the owner for a write of this block.
fn waits_for_a_write_of(h: &H, work: WorkNumber, block: &str) -> bool {
    waits_on_owner(h, work)
        .iter()
        .any(|wait| matches!(&wait.ends, driver::owner::Ends::Write { block: waited, .. } if waited.as_str() == block))
}

// A choice that people write, the owner's approval, is no block the architect writes, and no act of it touches the wait
// for it: a return that names the waits as dealt with and does nothing about it is taken, and the work still waits on the
// owner. Fails where the return is sent back for the approval, for which the architect can do nothing.
#[test]
fn a_return_that_deals_with_a_wait_for_the_owners_choice_nothing_was_done_about_is_taken() {
    let (mut h, ours, _, work) = a_work_waits_on_a_block_people_write(short_with_approval());
    assert!(waits_for_a_write_of(&h, work, "approval"));
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours), "sent back for {:?}", sent_back_for(&h, ours));
    assert!(
        waits_for_a_write_of(&h, work, "approval"),
        "the owner's approval still stands"
    );
}

// A block of words that people write is the architect's to write: a return that deals with the waits and does nothing
// about the wait for it is sent back naming it, and a talk that gives its reference, which leaves it to the owner, is
// taken. Guards the choice the architect has of clearing or leaving it, and that the wait stays the owner's when left.
#[test]
fn a_wait_for_words_the_architect_may_write_is_left_to_the_owner_by_a_talk_that_gives_its_reference() {
    let (mut h, ours, item, work) = a_work_waits_on_a_block_people_write(short_with_go_ahead());
    assert!(waits_for_a_write_of(&h, work, "go"));
    let standing = references_of_all(&h, ours, "owner_waits");
    deals_with_everything(&mut h, ours);
    assert_eq!(sent_back_for(&h, ours), standing);
    assert!(one_batch(
        &mut h,
        ours,
        "Say why the owner writes it.",
        vec![talk_about(item, WORDS, Some(standing[0].clone()))]
    ));
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours), "sent back for {:?}", sent_back_for(&h, ours));
    assert!(waits_for_a_write_of(&h, work, "go"), "the wait is still the owner's");
}

// The architect clears a wait for words it may write by writing them: the engine keeps the write as the disposition of
// that wait, the one it was given, and the return that deals with the waits is taken, the work going on. Fails where
// the write is kept as no disposition of the wait, or the return is sent back.
#[test]
fn a_write_of_the_words_a_work_waits_for_is_progress_and_clears_the_wait() {
    let (mut h, ours, item, work) = a_work_waits_on_a_block_people_write(short_with_go_ahead());
    let standing = references_of_all(&h, ours, "owner_waits");
    let disposed = |h: &H| {
        h.d()
            .work(ours)
            .unwrap()
            .work
            .records
            .dispositions_since(decide::Seq(0))
    };
    assert!(disposed(&h).is_empty());
    let write = BatchAct::Write {
        item: Named::Item(item),
        block: BlockId::from("go"),
        content: "Go ahead.".to_string(),
    };
    assert!(one_batch(&mut h, ours, "Write the go-ahead.", vec![write]));
    assert!(!waits_for_a_write_of(&h, work, "go"), "the wait is cleared");
    let disposed: Vec<String> = disposed(&h)
        .into_iter()
        .map(|disposition| disposition.reference)
        .collect();
    assert_eq!(
        disposed, standing,
        "the write disposed of the wait the architect was given"
    );
    let call = architect_calls(&mut h, ours, vec![tool("look")])[0];
    let checked = h
        .d()
        .check_owner_wait(ours, Some(call), &standing[0], &Default::default());
    assert!(matches!(checked.status, driver::OwnerWaitStatus::Gone(proof) if proof.reference == standing[0]));
    h.on(
        ours,
        Event::Done {
            halt: call,
            result: "The wait is cleared.".to_string(),
        },
    );
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours), "sent back for {:?}", sent_back_for(&h, ours));
}

// The original wait ends when a write makes its condition hold, even after an earlier refusal.
#[test]
fn checking_an_approval_after_a_write_requires_the_write_to_satisfy_the_condition() {
    let (mut h, ours, _, work) = a_work_waits_on_a_block_people_write(short_with_approval());
    let reference = references_of_all(&h, ours, "owner_waits").remove(0);
    let call = architect_calls(&mut h, ours, vec![tool("look")])[0];
    let status = |h: &H| {
        h.d()
            .check_owner_wait(ours, Some(call), &reference, &Default::default())
            .status
    };
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Waiting(_)));
    h.on(work, wrote("approval", Outsider::Person, Some("no")));
    assert!(waits_for_a_write_of(&h, work, "approval"));
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Undetermined(_)));

    h.on(work, wrote("approval", Outsider::Person, Some("no")));
    assert!(waits_for_a_write_of(&h, work, "approval"));
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Undetermined(_)));

    h.on(work, wrote("approval", Outsider::Person, Some("defer")));
    assert!(waits_for_a_write_of(&h, work, "approval"));
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Undetermined(_)));

    h.on(work, wrote("approval", Outsider::Person, Some("yes")));
    assert!(!waits_for_a_write_of(&h, work, "approval"));
    assert!(
        matches!(status(&h), driver::OwnerWaitStatus::Gone(proof) if proof.reference == reference),
        "the later approval satisfies the original condition"
    );

    h.on(work, wrote("approval", Outsider::Person, Some("yes")));
    assert!(
        matches!(status(&h), driver::OwnerWaitStatus::Gone(proof) if proof.reference == reference),
        "confirming the value again preserves evidence of the write that satisfied the condition"
    );
}

#[test]
fn a_write_between_two_failed_approvals_clears_the_original_wait() {
    let flow = short_gated(&[
        ("blocks/approval.toml", "values = [\"yes\", \"no\"]\nfrom = \"owner\"\n"),
        (
            "blocks/consent.toml",
            "values = [\"yes\", \"no\"]\ndefault = \"yes\"\nfrom = \"owner\"\n",
        ),
        (
            "tests/may_draft.toml",
            "says = \"The owner approved and consented\"\nkind = \"all\"\nreads = [\"approval\", \"consent\"]\nis = \"yes\"\n",
        ),
    ]);
    let (mut h, ours, _, work) = a_work_waits_on_a_block_people_write(flow);
    let reference = references_of_all(&h, ours, "owner_waits").remove(0);
    let call = architect_calls(&mut h, ours, vec![tool("look")])[0];
    let status = |h: &H| {
        h.d()
            .check_owner_wait(ours, Some(call), &reference, &Default::default())
            .status
    };
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Waiting(why) if why.contains("approval")));
    h.set_slots(0);

    let approve = |h: &mut H, consent| {
        h.on(work, wrote("approval", Outsider::Person, Some("no")));
        h.on(work, wrote("consent", Outsider::Person, Some(consent)));
        h.on(work, wrote("approval", Outsider::Person, Some("yes")));
    };
    approve(&mut h, "no");
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Undetermined(_)));
    approve(&mut h, "yes");
    assert_eq!(h.d().held(work), Some(decide::Holder::Slot));
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Gone(proof) if proof.reference == reference));
    approve(&mut h, "no");
    assert!(waits_for_a_write_of(&h, work, "consent"));
    assert!(
        matches!(status(&h), driver::OwnerWaitStatus::Gone(proof) if proof.reference == reference),
        "the middle approval satisfied the original condition"
    );
}

/// A delivered wait for the last cell's only input, under a separate pause.
fn a_paused_work_waits_for_its_request() -> (H, WorkNumber, WorkNumber, HaltId, String) {
    let flow = compiled(
        r#"name = "request_only"
        order = ["draft"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
        "#,
        &[("lines/main.toml", ""), ("blocks/request.toml", "from = \"owner\"\n")],
        &[(
            "draft",
            r#"title = "Draft"
            kind = "agent"
            line = "main"
            task = "Draft a plan from the request."
            watches = ["request"]
            [kinds]
            request = "last_and_latest"
            "#,
        )],
    );
    let mut h = H::with_slots(vec![project_architect(true), flow, plain()], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "A draft waiting for a request", "request_only"));
    h.let_on(work);
    assert!(waits_for_a_write_of(&h, work, "request"));
    let reference = format!("{item}/write/request");
    assert_eq!(
        references_of_all(&h, ours, "owner_waits"),
        std::slice::from_ref(&reference)
    );
    let call = architect_calls(&mut h, ours, vec![tool("look")])[0];
    assert!(matches!(
        h.d()
            .check_owner_wait(ours, Some(call), &reference, &Default::default())
            .status,
        driver::OwnerWaitStatus::Waiting(_)
    ));
    h.on(work, engine_pause("Wait for the review meeting."));
    assert!(waits_for_a_write_of(&h, work, "request"));
    (h, ours, work, call, reference)
}

// The last cell's only input has arrived. A separate pause can hold the round without holding the write wait open.
#[test]
fn a_new_version_clears_the_delivered_write_wait_while_a_pause_holds_the_round() {
    let (mut h, ours, work, call, reference) = a_paused_work_waits_for_its_request();
    h.on(work, wrote("request", Outsider::Person, None));
    assert!(!waits_for_a_write_of(&h, work, "request"));
    assert!(matches!(h.decision(work), Decision::Paused { cell } if cell.as_str() == "draft"));
    assert!(!has_a_round(&h, work));
    let checked = h
        .d()
        .check_owner_wait(ours, Some(call), &reference, &Default::default());
    assert!(matches!(checked.current, Some((number, Decision::Paused { .. }, _)) if number == work));
    assert!(
        matches!(checked.status, driver::OwnerWaitStatus::Gone(proof) if proof.reference == reference && proof.work == work.0),
        "the write has arrived and the draft now waits only for the pause to be lifted"
    );
    assert_eq!(rounds(&h.let_on(work)), [(work, "draft".to_string(), 1)]);
}

// An empty first version leaves the wait standing. The same wait ends once the owner supplies the input.
#[test]
fn only_the_write_with_new_input_clears_the_delivered_wait_after_an_empty_version() {
    let (mut h, ours, work, call, reference) = a_paused_work_waits_for_its_request();
    let check = |h: &H| {
        h.d()
            .check_owner_wait(ours, Some(call), &reference, &Default::default())
    };
    let request = BlockId::from("request");
    h.on(
        work,
        Event::Wrote {
            block: request.clone(),
            by: Outsider::Person,
            content: String::new(),
            matters: true,
            value: None,
        },
    );
    let records = &h.d().work(work).expect("the paused work is kept").work.records;
    let at = records
        .next_block_version(&request, None)
        .expect("the empty version is recorded");
    assert!(records.written_at(&request, at).is_some_and(|write| write.empty));
    assert!(waits_for_a_write_of(&h, work, "request"));
    assert!(matches!(
        check(&h).status,
        driver::OwnerWaitStatus::Undetermined(driver::UncheckedWait::NoEvidence)
    ));

    h.on(work, wrote("request", Outsider::Person, None));
    assert!(!waits_for_a_write_of(&h, work, "request"));
    assert!(matches!(h.decision(work), Decision::Paused { cell } if cell.as_str() == "draft"));
    assert!(
        matches!(check(&h).status, driver::OwnerWaitStatus::Gone(proof) if proof.reference == reference && proof.work == work.0),
        "the second write supplied the input that the original wait was for"
    );
}

// The last cell watches the approval, but the first cell's gate keeps it from waiting there for this version.
#[test]
fn a_gate_that_always_holds_this_version_identifies_the_delivered_write_wait() {
    let flow = compiled(
        r#"name = "short"
        order = ["draft", "review"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
        "#,
        &[
            ("lines/main.toml", ""),
            ("blocks/request.toml", "from = \"owner\"\n"),
            ("blocks/approval.toml", "from = \"owner\"\nvalues = [\"yes\", \"no\"]\n"),
            START_BLOCK,
        ],
        &[
            (
                "draft",
                r#"title = "Draft"
                kind = "agent"
                line = "main"
                task = "Draft the plan."
                watches = ["start", "request"]
                requires = { approval = "yes" }
                [kinds]
                start = "last_and_latest"
                request = "last_and_latest"
                "#,
            ),
            (
                "review",
                r#"title = "Review"
                kind = "agent"
                line = "main"
                task = "Review the approved plan."
                watches = ["approval"]
                [kinds]
                approval = "latest"
                "#,
            ),
        ],
    );
    let (mut h, ours, _, work) = a_work_waits_on_a_block_people_write(flow);
    let reference = references_of_all(&h, ours, "owner_waits").remove(0);
    let call = architect_calls(&mut h, ours, vec![tool("look")])[0];
    let status = |h: &H| {
        h.d()
            .check_owner_wait(ours, Some(call), &reference, &Default::default())
            .status
    };
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Waiting(why) if why.contains("approval")));
    h.on(work, wrote("approval", Outsider::Person, Some("yes")));
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Gone(proof) if proof.reference == reference));
}

// A newly applicable cell can wait for the opposite value of the same block and reuse the original reference.
#[test]
fn an_approval_for_an_earlier_cell_cannot_clear_the_delivered_wait_at_a_later_cell() {
    let flow = compiled(
        r#"name = "short"
        order = ["early", "late"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
        "#,
        &[
            ("lines/main.toml", ""),
            ("blocks/request.toml", "from = \"owner\"\n"),
            ("blocks/approval.toml", "from = \"owner\"\nvalues = [\"yes\", \"no\"]\n"),
            ("blocks/earlier.toml", "from = \"owner\"\nvalues = [\"yes\", \"no\"]\n"),
            START_BLOCK,
        ],
        &[
            (
                "early",
                r#"title = "Prepare"
            kind = "agent"
            line = "main"
            task = "Prepare the work."
            watches = ["request"]
            when = { earlier = "yes" }
            requires = { approval = "no" }
            [kinds]
            request = "last_and_latest"
            "#,
            ),
            (
                "late",
                r#"title = "Draft"
            kind = "agent"
            line = "main"
            task = "Draft the plan."
            watches = ["start", "request"]
            requires = { approval = "yes" }
            [kinds]
            start = "last_and_latest"
            request = "last_and_latest"
            "#,
            ),
        ],
    );
    let (mut h, ours, _, work) = a_work_waits_on_a_block_people_write(flow);
    let reference = references_of_all(&h, ours, "owner_waits").remove(0);
    let call = architect_calls(&mut h, ours, vec![tool("look")])[0];
    let status = |h: &H| {
        h.d()
            .check_owner_wait(ours, Some(call), &reference, &Default::default())
            .status
    };
    assert!(matches!(h.decision(work), Decision::Wait { at, .. } if at.as_str() == "late"));
    assert!(matches!(status(&h), driver::OwnerWaitStatus::Waiting(_)));

    h.on(work, wrote("earlier", Outsider::Person, Some("yes")));
    assert!(matches!(h.decision(work), Decision::Wait { at, .. } if at.as_str() == "early"));
    assert!(matches!(
        status(&h),
        driver::OwnerWaitStatus::Undetermined(driver::UncheckedWait::WriteOrigin)
    ));
    let todos = h.on(work, wrote("approval", Outsider::Person, Some("no")));
    assert_eq!(rounds(&todos), [(work, "early".to_string(), 1)]);
    assert!(matches!(
        status(&h),
        driver::OwnerWaitStatus::Undetermined(driver::UncheckedWait::WriteOrigin)
    ));
}

// A work with two questions has one answered, so that its cell runs; the owner puts the item on hold and the cell's
// round is sent back, the hold holding the next; the hold is lifted and the work hands in. The question that stands
// again is the same wait and is not told again, though the work waited for no one while its cell ran and while it was
// held. Fails where the architect is told of the question a second time.
#[test]
fn a_question_that_stands_again_after_the_item_was_held_is_not_told_again() {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "Two decisions for the owner", "asking"));
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", true), question("timing", true)];
    h.returns(work, came);
    let notices = entries(&h, ours, "owner_waits");
    assert_eq!(notices.len(), 2);
    let version = waits_on_owner(&h, work)
        .into_iter()
        .find_map(|wait| match wait.ends {
            driver::owner::Ends::Answer {
                question,
                version: Some(version),
            } if question == "scope" => Some(version),
            _ => None,
        })
        .expect("the scope question waits");
    h.on(
        work,
        Event::Answer {
            question: "scope".to_string(),
            version,
            option: 1,
            why: None,
        },
    );
    assert!(
        h.change(item, store::ItemChange::Hold(Some("Held a while.".to_string())))
            .0
    );
    h.returns(work, writes_unasked("text"));
    assert!(
        matches!(h.decision(work), Decision::GoOn { .. }),
        "the hold holds the sent-back round: {:?}",
        h.decision(work)
    );
    assert_eq!(h.d().held(work), Some(decide::Holder::Stopped));
    assert!(h.change(item, store::ItemChange::Hold(None)).0);
    h.hands_in(work, &[]);
    assert_eq!(waits_on_owner(&h, work).len(), 1, "the other question stands");
    assert_eq!(
        entries(&h, ours, "owner_waits"),
        notices,
        "the question that stands again is not told again"
    );
}

#[test]
fn first_enabling_answers_gives_the_idle_architect_the_switch_and_existing_wait_together() {
    let (mut h, top, ours) = with_project_architect();
    let (item, todos) = ask_the_owner(&mut h, top);
    assert!(todos.is_empty(), "the question was gathered while the switch was off");

    let todos = h.set_architect_answers(true);
    assert_eq!(rounds(&todos), [(ours, "K1".to_string(), 1)]);
    assert!(architect_input(&h, ours, "answering").contains("switched on"));
    was_told_wait(&h, ours, item, "scope");
}

#[test]
fn enabling_answers_hands_on_a_wait_an_older_run_can_still_consume() {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    let (_, work) = h.add(under(top, "a work with twenty questions", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = (1..=20).map(|n| question(&format!("scope-{n:02}"), true)).collect();
    assert!(h.returns(work, came).is_empty());
    let (queued, todos) = ask_the_owner(&mut h, top);
    assert!(todos.is_empty(), "the architect is still busy");
    h.set_architect_answers(false);
    h.hands_in(ours, &[]);
    assert!(architect_input(&h, ours, "answering").contains("switched off"));
    assert!(architect_input(&h, ours, "owner_waits").contains("scope-20:"));
    let before = entries(&h, ours, "owner_waits");
    assert_eq!(before.len(), 21);

    h.set_architect_answers(true);
    let after = entries(&h, ours, "owner_waits");
    assert_eq!(&after[..21], &before);
    assert_eq!(after.len(), 41, "only the twenty already given need another copy");
    assert_eq!(&after[21..], &before[..20]);
    h.hands_in(ours, &[]);
    assert!(architect_input(&h, ours, "answering").contains("switched on"));
    assert!(
        !h.hands_in(ours, &[]).is_empty(),
        "one wait remains after the first slice"
    );
    assert!(architect_input(&h, ours, "owner_waits").contains("scope-20:"));
    assert!(h.hands_in(ours, &[]).is_empty());
    assert!(before[20].contains(&format!("{queued} \"a work that asks\"")));
}

fn stop_with_the_works_going_on(h: &mut H) {
    let now = h.now();
    h.dm()
        .ask_to_stop(now, true, store::OnRestart::GoOn)
        .expect("the next opening lets the works go on");
}

// A batch reopens a work that ended after one move. Its next limit names the cell as the installed flow now has it.
#[test]
fn a_batch_reopen_reads_the_limits_of_the_flow_it_reopens_on() {
    let architect = project_architect(true);
    let mut h = H::with_slots(vec![architect.clone(), short_as(["D1", "M1"], ""), plain()], SLOTS);
    // The version tests check the store across each setup move. Check it here from the batch reopen onward.
    h.checking = false;
    let (top, ours) = start_architect(&mut h);
    let (item, work) = h.add(under(top, "A plan to revisit", "short"));
    stop_with_the_works_going_on(&mut h);
    h.install(vec![
        architect.clone(),
        short_as(["D2", "M1"], r#"earlier_ids = [{ ids = { D1 = "D2" } }]"#),
        plain(),
    ]);
    assert_eq!(h.d().work(work).unwrap().work.flows.len(), 2);
    let (_, release) = h.changes(vec![(item, Asked::Cancel)]).expect("the item is cancelled");
    h.released(release);
    // Its round under way, which began as it was added under the root that runs, ends as it was stopped, and the work
    // lets go of what it held.
    let stopped = h.stops(work);
    h.released(stopped);
    stop_with_the_works_going_on(&mut h);
    h.install(vec![
        architect,
        short_as(
            ["D3", "M1"],
            r#"earlier_ids = [{ ids = { D1 = "D2" } }, { ids = { D2 = "D3" } }]"#,
        ),
        plain(),
    ]);
    assert!(!h.d().work(work).unwrap().on.installed());
    h.set_architect_answers(true);
    let call = asks_a_batch(&mut h, ours);
    h.checking = true;
    let reopened = h.act_batch(
        ours,
        call,
        "Continue the plan.",
        vec![BatchAct::Change {
            item: Named::Item(item),
            change: Changing::Reopen,
        }],
    );
    assert!(reopened.made(), "{reopened:?}");
    assert_eq!(h.d().work(work).unwrap().work.flows.len(), 3);
    h.hands_in(ours, &[]);
    h.let_on(work);
    for _ in 0..3 {
        h.returns(work, Came::works(Vec::new(), Vec::new()));
    }
    let reference = format!("{item}/cell-limit/D3/0");
    assert_eq!(references_of_all(&h, ours, "owner_waits"), vec![reference.clone()]);
    let call = architect_calls(&mut h, ours, vec![tool("look")])[0];
    let checked = h
        .d()
        .check_owner_wait(ours, Some(call), &reference, &Default::default());
    assert!(matches!(checked.status, driver::OwnerWaitStatus::Waiting(_)));
}

#[test]
fn installing_the_wait_watch_with_answers_on_hands_on_an_old_wait_once() {
    let mut h = H::with_slots(vec![project_architect(false), asking()], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, todos) = ask_the_owner(&mut h, top);
    assert!(todos.is_empty(), "the old flow gathers the question");
    let after = Time(h.clock + 10 * 60 * 1000);
    let todos = h.tick(after, None);
    assert_eq!(rounds(&todos), [(ours, "K1".to_string(), 1)]);
    assert!(architect_input(&h, ours, "happened").contains("scope"));
    assert!(h.hands_in(ours, &[]).is_empty(), "the old notice is consumed");

    stop_with_the_works_going_on(&mut h);
    let todos = h.install(vec![project_architect(true), asking()]);
    assert_eq!(rounds(&todos), [(ours, "K1".to_string(), 1)]);
    assert!(architect_input(&h, ours, "answering").contains("switched on"));
    was_told_wait(&h, ours, item, "scope");
    assert!(h.hands_in(ours, &[]).is_empty());

    stop_with_the_works_going_on(&mut h);
    let todos = h.install(vec![project_architect(true), asking()]);
    assert!(todos.is_empty(), "the same flow has nothing new to hand on");
    assert_eq!(entries(&h, ours, "owner_waits").len(), 1);
}

/// The short flow after its first cell gains an owner's approval as its precondition.
fn short_with_approval() -> flow::Compiled {
    short_gated(&[
        (
            "blocks/approval.toml",
            "values = [\"yes\", \"no\", \"defer\"]\nfrom = \"owner\"\n",
        ),
        (
            "tests/may_draft.toml",
            "says = \"The owner let the work draft its plan\"\nkind = \"all\"\nreads = [\"approval\"]\nis = \"yes\"\n",
        ),
    ])
}

/// The short flow after its first cell gains the owner's go-ahead, which people write in words, as its precondition.
fn short_with_go_ahead() -> flow::Compiled {
    short_gated(&[
        ("blocks/go.toml", "from = \"owner\"\n"),
        (
            "tests/may_draft.toml",
            "says = \"The owner wrote the go-ahead\"\nkind = \"any_content\"\nreads = [\"go\"]\n",
        ),
    ])
}

/// The short flow whose first cell requires the test `may_draft`, as these files of the gate make it.
fn short_gated(gate: &[(&str, &str)]) -> flow::Compiled {
    let flow = r#"
        name = "short"
        order = ["draft", "merge"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/request.toml", "from = \"owner\"\n"),
        ("blocks/plan.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        START_BLOCK,
        DEPENDENCIES_BLOCK,
        RUNNING_BLOCK,
    ];
    let parts: Vec<(&str, &str)> = parts.iter().chain(gate).copied().collect();
    let draft = r#"
        title = "Draft"
        kind = "agent"
        line = "main"
        task = "Draft the plan from the request."
        requires = { test = "may_draft" }
        watches = ["start", "request"]
        reads = ["deps"]
        outputs = ["plan"]
        [kinds]
        start = "last_and_latest"
        request = "last_and_latest"
        deps = "latest"
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["plan"]
        outputs = ["merged"]
    "#;
    compiled(flow, &parts, &[("draft", draft), ("merge", merge)])
}

#[test]
fn moving_a_work_to_a_flow_that_waits_on_the_owner_tells_the_existing_architect_once() {
    let upgraded = || vec![project_architect(true), short_with_approval(), plain()];
    let mut h = H::with_slots(vec![project_architect(true), short(), plain()], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (dependency, _) = h.add(NewItem {
        project: "two".to_string(),
        ..new_item("an unfinished dependency", &[], "plain")
    });
    // On hold, it begins nothing though the item that depends on it runs.
    assert!(
        h.change(dependency, store::ItemChange::Hold(Some("Not yet.".to_string())))
            .0
    );
    let (item, work) = h.add(NewItem {
        under: vec![top],
        ..new_item("a work that will need approval", &[dependency], "short")
    });
    assert_eq!(h.decision(work), waits_for_dependencies("draft"));
    assert!(waits_on_owner(&h, work).is_empty());
    assert!(entries(&h, ours, "owner_waits").is_empty());

    stop_with_the_works_going_on(&mut h);
    let todos = h.install(upgraded());
    assert!(waits_on_owner(&h, work).iter().any(|wait| {
        matches!(&wait.ends, driver::owner::Ends::Write { block, .. } if block.as_str() == "approval")
    }));
    assert_eq!(rounds(&todos), [(ours, "K1".to_string(), 1)]);
    was_told_wait(&h, ours, item, "approval");
    assert!(h.hands_in(ours, &[]).is_empty());

    stop_with_the_works_going_on(&mut h);
    assert!(h.install(upgraded()).is_empty());
    assert_eq!(entries(&h, ours, "owner_waits").len(), 1);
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
    h.open(a);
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
        leaves = 3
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
    // The entries of the items added before the batch are written already.
    let written_to = |h: &H| {
        let theirs = h.reader.load(two.theirs).expect("the work loads");
        (theirs.records.written.iter())
            .filter(|w| w.block.as_str() == HAPPENED)
            .count()
    };
    let written_before = written_to(&h);
    h.arm(plan);
    let now = h.now();
    let done = (h.dm()).act_batch(now, (two.ours, two.call), why, acts(), &Default::default(), |batched| {
        format!("{batched:?}")
    });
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
    assert_eq!(written_to(&h), written_before, "the entry is kept");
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

/// What the record of what happened of the work says, each entry in order, as this driver holds it.
fn told_by(driver: &Driver, work: WorkNumber) -> Vec<String> {
    let kept = driver.work(work).expect("the work is there");
    let versions = decide::versions(&kept.work.records);
    (versions.get(&HAPPENED.into()).into_iter().flatten())
        .map(|v| {
            (kept.work.contents.get(&(HAPPENED.into(), v.at)))
                .map(|c| c.read().expect("the text is held").to_string())
                .expect("each version has its text")
        })
        .filter(|entry| !entry.contains(" was added by "))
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
    // The driver opened pauses a work in the store beside the harness's, which is not the one tested from here on.
    h.checking = false;
    let (mut driver, _) = opened.expect("the driver opens, though the records of one work cannot be held");
    let hold = driver.fault_hold(wa).expect("the driver stopped the work");
    assert!(matches!(
        hold.cause,
        Some(driver::FaultCause::Refused(engine::Refused::RunLacks {
            what: "the time of one of its rounds",
            ..
        }))
    ));
    let mut wanted = before;
    wanted.push(format!(
        "{a} \"a\" is stuck: the work's records of run 1 lack the time of one of its rounds, so the run cannot be \
         carried on."
    ));
    assert_eq!(told_by(&driver, ours), wanted);
    assert_eq!(driver.note_unreadable(now, PROJECT), Ok(true));
    (driver.outside(now, PROJECT, "main", "Main is at 2.")).expect("the driver takes what the outside says");
    wanted.push("The engine added the observation O1: A work the engine could not hold".to_string());
    assert_eq!(told_by(&driver, ours), wanted);
    (driver.outside(now, PROJECT, "main", "Main is at 3.")).expect("the driver takes what the outside says");
    assert_eq!(told_by(&driver, ours), wanted, "told once");
}

// A work whose pause the store did not take is told stuck with why the save was refused. Expected from the store's own
// refusal. Fails where the cause is left out, or another is said.
#[test]
fn a_work_held_because_the_store_did_not_take_its_save_is_told_stuck_with_the_refusal() {
    let mut h = harness(SLOTS);
    let (top, ours, _) = architect(&mut h);
    let (a, wa) = h.add(under(top, "a", "plain"));
    let before = told(&h, ours);
    h.arm(Plan::Diverge { n: 1 });
    let now = h.now();
    h.dm()
        .pause_unsaved(now, wa, &divergence(), "engine")
        .expect("the driver goes on");
    h.outside("main", "Main is at 2.");
    let mut wanted = before;
    wanted.push(format!("{a} \"a\" is stuck: {}.", divergence()));
    assert_eq!(told(&h, ours), wanted);
}

// An item whose every dependency stopped is told the architect once, naming the item, each dependency and why it is
// not going on, the reason of a hold among them: not while one of them goes on, and not again while they stand so.
// Expectations from the rule that a deliberate hold, a missing dependency and a stop to handle are told apart.
// Fails where it is told while a dependency goes on, is left out, or is told twice.
#[test]
fn an_item_whose_dependencies_all_stopped_is_told_once_with_why_each_did() {
    let mut h = H::with_slots(vec![project_architect(true), short(), plain()], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (waited, waited_work) = h.add(under(top, "waited", "plain"));
    // The held item depends on the other, so it has begun no round and waits under its hold.
    let (held, _) = h.add(NewItem {
        under: vec![top],
        ..new_item("held", &[waited], "short")
    });
    assert!(h.change(held, store::ItemChange::Hold(Some("Not yet.".to_string()))).0);
    let (item, work) = h.add(NewItem {
        under: vec![top],
        ..new_item("waiting", &[held, waited], "short")
    });
    let waiting = |h: &H| -> Vec<String> {
        let mut told = told(h, ours);
        told.retain(|entry| entry.contains("none of which is going on"));
        told
    };
    h.let_on(waited_work);
    h.let_on(work);
    assert_eq!(waiting(&h), Vec::<String>::new(), "one of them goes on");

    super::outage::fails(&mut h, waited_work, decide::run::Failure::Other, None);
    let said = waiting(&h);
    let [entry] = said.as_slice() else {
        panic!("told once, found {said:?}");
    };
    for part in [
        format!("{item} \"waiting\""),
        format!("{held} \"held\""),
        format!("{waited} \"waited\" is paused"),
        "Not yet.".to_string(),
    ] {
        assert!(entry.contains(&part), "{part} is not in: {entry}");
    }
    h.outside("main", "Main is at 2.");
    assert_eq!(waiting(&h), said, "told once");
}

// A running item that waits only for an item of another project outside the running scope is told the architect, who
// would otherwise hear nothing of a wait that no open of its own project ends. The architect's root is open, and the item
// stands under it. Reference: acceptance 7 of #1805; the words are those of `flow/data/happened.toml`. Fails where the
// wait is told to no one, or where the open of one project brings in the item of the other.
#[test]
fn an_item_waiting_for_one_of_another_project_outside_the_scope_is_told_the_architect() {
    let mut h = H::with_slots(vec![project_architect(true), short(), plain()], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (elsewhere, _) = h.add(NewItem {
        project: "other".to_string(),
        ..new_item("elsewhere", &[], "short")
    });
    let (item, _) = h.add(NewItem {
        under: vec![top],
        ..new_item("waiting", &[elsewhere], "short")
    });
    let mut said = told(&h, ours);
    said.retain(|entry| entry.contains("none of which is going on"));
    assert_eq!(
        said,
        [format!(
            "{item} \"waiting\" waits for items none of which is going on: {elsewhere} \"elsewhere\" is outside the \
             running scope."
        )]
    );
}

// A restart does not tell the architect again of an item whose dependencies had all stopped before it. Expected from
// what stands at an opening being no news. Fails where it is told a second time.
#[test]
fn a_restart_does_not_tell_again_that_an_items_dependencies_all_stopped() {
    let mut h = H::with_slots(vec![project_architect(true), short(), plain()], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (waited, waited_work) = h.add(under(top, "waited", "plain"));
    let (_, work) = h.add(NewItem {
        under: vec![top],
        ..new_item("waiting", &[waited], "short")
    });
    h.let_on(waited_work);
    h.let_on(work);
    super::outage::fails(&mut h, waited_work, decide::run::Failure::Other, None);
    let before = told(&h, ours);
    assert!(
        before.iter().any(|entry| entry.contains("none of which is going on")),
        "{before:?}"
    );
    h.restart();
    h.outside("main", "Main is at 2.");
    let after: Vec<String> = (told(&h, ours).into_iter())
        .filter(|entry| entry.contains("none of which is going on"))
        .collect();
    assert_eq!(after.len(), 1, "told once: {after:?}");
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

#[test]
fn adding_a_root_reissues_a_query_once_when_two_notices_reach_the_architect() {
    let mut db = Db::new();
    db.results_not_kept.insert("query".into());
    let mut h = H::with_db(db, vec![project_architect(false)], slots_of(SLOTS), None);
    let (_, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    assert_eq!(h.round(ours).1, "K1");
    let calls = h.returns(ours, Came::asks(vec![tool("query")]));
    let [
        Todo {
            effect: Effect::Halt { halt, .. },
            ..
        },
    ] = calls.as_slice()
    else {
        panic!("the architect asked one query: {calls:?}");
    };
    h.on(ours, engine_pause("A round of it failed."));

    // The result is held in memory. Inspect the driver's replay batches directly.
    h.checking = false;
    assert!(h.answer(ours, *halt).is_empty());
    assert!(h.reopen().is_empty());
    assert!(
        h.open_what_the_start_closed().is_empty(),
        "the engine's pause holds the run"
    );
    let now = h.now();
    let resumed = h
        .dm()
        .happened(now, ours, Event::Resumed)
        .expect("the architect resumes");
    assert_eq!(resumed, calls);

    let workflows = ["nightly.yml".to_string(), "weekly.yml".to_string()];
    h.dm().declare_nightly(PROJECT, &workflows);
    for (workflow, run) in workflows.iter().zip([1, 2]) {
        assert!(
            h.dm()
                .keep_nightly(nightly_failed(workflow, run, now.0))
                .expect("the reading is kept")
        );
    }
    let now = h.now();
    let (_, _, todos, _) = h
        .dm()
        .add(
            now,
            NewItem {
                flow: "architect".into(),
                ..root("two")
            },
            &Actor::Owner,
        )
        .expect("the other project's root is added");
    assert_eq!(
        told(&h, ours),
        [
            "The nightly workflow nightly.yml failed on main, in the run https://github.example/runs/1.",
            "The nightly workflow weekly.yml failed on main, in the run https://github.example/runs/2.",
        ],
    );
    assert_eq!(todos, calls, "both notices leave one query to be recovered");
}

// A run woken by the owner's words has no wait entry in its slice, so its calls are counted at its finish as ever, and
// the run after it, given a wait that came while its call was out, is tracked: the answer that clears the wait is
// progress, and ends the one run before it in a row of one, at the result. Fails where the two kinds of run are not
// read as one row of the cell.
#[test]
fn a_run_given_no_wait_and_a_run_that_clears_one_make_one_row_of_the_cell() {
    let (mut h, top, ours) = with_project_architect();
    // The calls up to the architect's batch are checked after each by other tests of this module, and what this test
    // holds of them it asserts itself; the check of the batch holds all the store has.
    h.checking = false;
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (_, talked) = h.add(under(top, "a work the owner talks of", "plain"));
    let todos = h.on(
        talked,
        Event::Talked {
            to: work::talk::Who::Architect,
            who: work::talk::Who::Owner,
            after: 0,
            text: "Keep it for later.".to_string(),
        },
    );
    assert!(
        rounds(&todos)
            .iter()
            .any(|(work, cell, _)| *work == ours && cell == "K1")
    );
    let tracks = |h: &H| h.d().work(ours).unwrap().work.records.call_progress.len();
    let [look] = architect_calls(&mut h, ours, vec![tool("look")]).try_into().unwrap();
    assert_eq!(tracks(&h), 0, "the run was given no wait");
    // A wait comes while the call is out: the run entered for the result is given it.
    let (item, _) = ask_the_owner(&mut h, top);
    h.answer(ours, look);
    h.checking = true;
    assert!(call_samples(&h, ours).is_empty());
    let call = asks_a_batch(&mut h, ours);
    assert_eq!(tracks(&h), 1, "the run was given the wait");
    assert!(call_samples(&h, ours).is_empty());
    let batched = h.act_batch(ours, call, "Answer the current question.", vec![scope_answer(&h, item)]);
    assert!(batched.made(), "{batched:?}");
    let records = &h.d().work(ours).unwrap().work.records;
    let completed = records.done.last().unwrap().at;
    assert!(decide::streaks(&records.before(completed)).is_empty());
    assert_eq!(call_samples(&h, ours), [(completed, 1)]);
    h.hands_in(ours, &[]);
    assert_eq!(call_samples(&h, ours), [(completed, 1)]);
    h.restart();
    assert_eq!(call_samples(&h, ours), [(completed, 1)]);
}

// A finish that asks for three calls is settled by the last result, whichever call it is and whether or not it brought
// evidence or was refused: the answer that cleared the wait is the second result, and the refused batch is the last.
// Fails where the run settles at the call that brought the evidence, or where a refused batch ends it as no progress.
#[test]
fn the_last_result_of_three_calls_settles_the_run_whatever_it_is() {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, _) = ask_the_owner(&mut h, top);
    let [look] = architect_calls(&mut h, ours, vec![tool("look")]).try_into().unwrap();
    h.answer(ours, look);
    let [first, second, third] = architect_calls(&mut h, ours, vec![tool("look"), tool("act"), tool("act")])
        .try_into()
        .unwrap();
    h.answer(ours, first);
    let answer = scope_answer(&h, item);
    let batched = h.act_batch(ours, second, "Answer the current question.", vec![answer.clone()]);
    assert!(batched.made(), "{batched:?}");
    assert!(call_samples(&h, ours).is_empty(), "one result is outstanding");
    // The wait is answered, so that the same answer is refused.
    let refused = h.act_batch(ours, third, "Answer it again.", vec![answer]);
    assert!(!refused.made());
    let records = &h.d().work(ours).unwrap().work.records;
    let completed = records.done.last().unwrap().at;
    assert!(decide::streaks(&records.before(completed)).is_empty());
    assert_eq!(call_samples(&h, ours), [(completed, 1)]);
}

/// The architect's round under way returns, dealing with everything it was given, the waits among it.
fn deals_with_everything(h: &mut H, ours: WorkNumber) -> Vec<Todo> {
    let (run, ..) = h.round(ours);
    let kept = h.d().work(ours).expect("the architect's work");
    let given: Vec<_> = (kept.work.records.started_of(run))
        .expect("the run's start")
        .basis
        .keys()
        .cloned()
        .collect();
    h.returns(ours, Came::works(given, Vec::new()))
}

/// The references of the waits that the round under way, the architect's, was sent back for as standing, in order; none
/// where it was sent back for none, or not sent back.
fn sent_back_for(h: &H, ours: WorkNumber) -> Vec<String> {
    sent_back_by(h, ours, "owner_waits")
}

/// As [`sent_back_for`], each wait said of the block of this name, as the return named it: the name the flow gives the
/// block of waits, or a group's that holds it.
fn sent_back_by(h: &H, ours: WorkNumber, name: &str) -> Vec<String> {
    let mut references: Vec<String> = sent_back_kinds(h, ours, name)
        .into_iter()
        .map(|(_, reference)| reference)
        .collect();
    references.sort();
    references
}

/// As [`sent_back_by`], each wait with the key of the thing wrong it was sent back for: `wait_stands` where the
/// architect may leave it to the owner, `wait_answerable` where only an answer clears it. In the order given.
fn sent_back_kinds(h: &H, ours: WorkNumber, name: &str) -> Vec<(&'static str, String)> {
    let (.., given) = h.round(ours);
    let Given::SentBack(unmet) = given else {
        return Vec::new();
    };
    (unmet.into_iter())
        .filter_map(|unmet| match &unmet {
            Unmet::WaitStands {
                block: named,
                reference,
            }
            | Unmet::WaitAnswerable {
                block: named,
                reference,
            } => {
                assert_eq!(*named, block(name), "the name the return gave the block");
                Some((unmet.key(), reference.clone()))
            }
            _ => None,
        })
        .collect()
}

/// The references of the architect's entries of waits, in order.
fn references_of_all(h: &H, ours: WorkNumber, waits: &str) -> Vec<String> {
    let mut references: Vec<String> = (entries(h, ours, waits).iter())
        .map(|entry| entry.lines().next().expect("an entry has a first line").to_string())
        .collect();
    references.sort();
    references
}

/// Whether the architect's return was taken: no round of its work that is to be given is one that sends it back.
fn was_taken(h: &H, ours: WorkNumber) -> bool {
    h.d().pending().iter().all(|todo| {
        todo.work != ours
            || !matches!(
                &todo.effect,
                Effect::Round {
                    given: Given::SentBack(_),
                    ..
                }
            )
    })
}

// A batch that answers a question and then writes a remark on it is refused at the remark, so that it makes nothing
// and the question stays open. A return that then names the waits as dealt with is sent back naming each wait that
// stands, though the architect was told of each before the batch. Fails where the return is taken, or the sent-back
// names a wait that does not stand, or leaves one out.
#[test]
fn a_return_that_deals_with_the_waits_after_a_refused_batch_is_sent_back_naming_the_waits_that_stand() {
    let (mut h, ours, item, work) = three_questions_asked();
    let standing = references_of_all(&h, ours, "owner_waits");
    assert_eq!(standing.len(), 3);
    let version = version_of(&h, work, "other");
    let answer = BatchAct::Answer {
        item: Named::Item(item),
        question: "other".to_string(),
        version,
        option: 1,
    };
    let note = remark_on(item, "other", version, "Chosen.");
    assert!(!one_batch(&mut h, ours, "Answer and note.", vec![answer, note]));
    assert_eq!(version_of(&h, work, "other"), version, "the question stays open");
    deals_with_everything(&mut h, ours);
    assert_eq!(sent_back_for(&h, ours), standing);
}

// A wait that stands only once the work reaches its merge is told then, and a batch refused after that, here for an
// answer to the question at a version that is not its latest, leaves it standing: a return that names the waits as dealt
// with is sent back naming it. Fails where the return is taken.
#[test]
fn a_return_that_deals_with_a_wait_standing_only_at_the_merge_is_sent_back_after_a_refused_answer() {
    let mut h = H::with_slots(vec![project_architect(true), asking_with_merge_gate(true)], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "a work with a merge gate", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", false)];
    h.returns(work, came);
    assert!(entries(&h, ours, "owner_waits").is_empty());
    let todos = h.hands_in(work, &[("checked", None)]);
    assert_eq!(rounds(&todos), [(ours, "K1".to_string(), 1)]);
    let standing = references_of_all(&h, ours, "owner_waits");
    assert_eq!(standing.len(), 1);

    let old = BatchAct::Answer {
        item: Named::Item(item),
        question: "scope".to_string(),
        version: version_of(&h, work, "scope") + 1,
        option: 1,
    };
    assert!(!one_batch(&mut h, ours, "Answer an old version.", vec![old]));
    deals_with_everything(&mut h, ours);
    assert_eq!(sent_back_for(&h, ours), standing);
}

// A return is sent back for a wait that stands whatever the batch before it did to the question, and a batch made that
// answers the question clears the wait, so that the same return is taken. Fails where either does the other's.
#[test]
fn a_return_that_deals_with_a_wait_the_architect_answered_is_taken() {
    let mut h = H::with_slots(vec![project_architect(true), asking_with_merge_gate(true)], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "a work with a merge gate", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", false)];
    h.returns(work, came);
    h.hands_in(work, &[("checked", None)]);
    let answer = scope_answer(&h, item);
    assert!(one_batch(&mut h, ours, "Answer it.", vec![answer]));
    assert!(waits_on_owner(&h, work).is_empty());
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
}

// A remark on the question of a wait only the owner clears, and a talk that names the reference of such a wait, each
// explain it: a return that names the waits as dealt with is sent back for the wait nothing was done about alone, here
// the question the architect may answer, and taken once it is answered too. Fails where an explanation does not count,
// or counts for a wait it is not of.
#[test]
fn a_return_is_sent_back_only_for_the_waits_nothing_was_done_about() {
    let (mut h, ours, item, work) = three_questions_asked();
    let timing = reference_of(&h, ours, "timing");
    let other = reference_of(&h, ours, "other");
    let scope = remark_on(
        item,
        "scope",
        version_of(&h, work, "scope"),
        "Only you can approve the scope.",
    );
    let talk = talk_about(item, WORDS, Some(timing));
    assert!(one_batch(
        &mut h,
        ours,
        "Explain what only the owner clears.",
        vec![scope, talk]
    ));
    deals_with_everything(&mut h, ours);
    assert_eq!(sent_back_for(&h, ours), std::slice::from_ref(&other));

    let answer = BatchAct::Answer {
        item: Named::Item(item),
        question: "other".to_string(),
        version: version_of(&h, work, "other"),
        option: 1,
    };
    assert!(one_batch(
        &mut h,
        ours,
        "Answer the one the architect may answer.",
        vec![answer]
    ));
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
}

// A return that names the waits as dealt with is sent back for a question the architect may answer as one that no remark
// or talk explains, though it made both, and for the questions only the owner answers as ones it may leave to the owner,
// saying why. Fails where a wait is told as the other kind, or where an explanation of the one the architect may answer
// counts.
#[test]
fn a_question_the_architect_may_answer_is_sent_back_as_one_a_remark_or_a_talk_does_not_explain() {
    let (mut h, ours, item, work) = three_questions_asked();
    let scope = reference_of(&h, ours, "scope");
    let timing = reference_of(&h, ours, "timing");
    let other = reference_of(&h, ours, "other");
    let note = remark_on(
        item,
        "other",
        version_of(&h, work, "other"),
        "Only you can decide this.",
    );
    let talk = talk_about(item, WORDS, Some(other.clone()));
    assert!(one_batch(
        &mut h,
        ours,
        "Explain what the architect may answer.",
        vec![note, talk]
    ));
    deals_with_everything(&mut h, ours);
    let mut expected = vec![
        ("wait_answerable", other),
        ("wait_stands", scope),
        ("wait_stands", timing),
    ];
    expected.sort();
    let mut kinds = sent_back_kinds(&h, ours, "owner_waits");
    kinds.sort();
    assert_eq!(kinds, expected);
}

fn reservation(
    item: ItemNumber,
    question: &str,
    version: u64,
    kind: work::remark::Reservation,
    text: &str,
) -> BatchAct {
    BatchAct::Remark {
        item: Named::Item(item),
        question: question.to_string(),
        version,
        text: text.to_string(),
        reservation: Some(kind),
        awaits: None,
    }
}

#[test]
fn a_reserved_question_stays_with_the_owner_when_it_blocks_after_restart() {
    let (mut h, top, ours) = reservation_trial(project_architect(true), asking_with_merge_gate(true));
    let (item, work) = h.add(under(top, "A decision the owner reserved", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", false)];
    h.returns(work, came);
    assert!(entries(&h, ours, "owner_waits").is_empty());
    assert!(one_batch(
        &mut h,
        ours,
        "Hand the decision to the owner before the check.",
        vec![reservation(
            item,
            "scope",
            1,
            work::remark::Reservation::OwnerDecision,
            WORDS
        )],
    ));
    deals_with_everything(&mut h, ours);
    // Verify the saved handoff before opening it with a new driver.
    h.check();
    h.restart();

    let todos = h.hands_in(work, &[("checked", None)]);
    assert!(entries(&h, ours, "owner_waits").is_empty());
    assert!(rounds(&todos).iter().all(|(work, ..)| *work != ours));
    let waits = waits_on_owner(&h, work);
    let [wait] = waits.as_slice() else {
        panic!("the owner waits on one question: {waits:?}");
    };
    assert!(matches!(&wait.ends, driver::owner::Ends::Answer { question, .. } if question == "scope"));
    let kept = h.d().work(work).unwrap();
    assert_eq!(h.d().architect_for_wait(kept, &wait.ends), None);

    message_to_architect(&mut h, ours, "Please review the next release's schedule.");
    assert_eq!(h.round(ours).1, "K1", "the owner's message starts a new round");
    assert!(entries(&h, ours, "owner_waits").is_empty(), "the handoff still applies");

    h.set_architect_answers(false);
    assert_eq!(waits_on_owner(&h, work), waits);
    h.on(
        work,
        Event::Answer {
            question: "scope".to_string(),
            version: 1,
            option: 1,
            why: None,
        },
    );
    assert!(waits_on_owner(&h, work).is_empty());
    h.check();
}

/// Two flows suffice for a question and its architect. Check the store at the outcomes the tests assert,
/// without re-reading every work between the setup and each return.
fn reservation_trial(architect: flow::Compiled, worker: flow::Compiled) -> (H, ItemNumber, WorkNumber) {
    let mut h = H::with_slots(vec![architect, worker], SLOTS);
    h.checking = false;
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    (h, top, ours)
}

fn revoked_reservation(acknowledged: bool) {
    use work::remark::Reservation::{NoLongerReserved, ProjectRule};

    let (mut h, top, ours) = reservation_trial(project_architect(true), asking());
    h.hands_in(ours, &[]);
    let (item, _) = ask_the_owner(&mut h, top);
    let reference = reference_of(&h, ours, "scope");
    assert!(one_batch(
        &mut h,
        ours,
        "Explain the project rule.",
        vec![reservation(item, "scope", 1, ProjectRule, WORDS)],
    ));
    if acknowledged {
        deals_with_everything(&mut h, ours);
        assert!(was_taken(&h, ours));
        h.set_architect_answers(false);
    }
    let progress = |h: &H| {
        h.d()
            .work(ours)
            .unwrap()
            .work
            .records
            .dispositions_since(decide::Seq(0))
    };
    let before = progress(&h);
    assert!(before.iter().any(|wait| wait.reference == reference));
    assert!(one_batch(
        &mut h,
        ours,
        "The owner delegated the decision.",
        vec![reservation(
            item,
            "scope",
            1,
            NoLongerReserved,
            "I will finish this once the report arrives."
        )],
    ));
    assert_eq!(progress(&h), before);
    if acknowledged {
        assert_eq!(references_of_all(&h, ours, "owner_waits").len(), 1);
        h.set_architect_answers(true);
    }
    assert_eq!(
        references_of_all(&h, ours, "owner_waits").len(),
        if acknowledged { 2 } else { 1 }
    );
    if acknowledged {
        // The result of the act can start a round before the new notice is handed to it.
        h.returns(ours, Came::works(Vec::new(), Vec::new()));
    }
    deals_with_everything(&mut h, ours);
    assert!(
        !was_taken(&h, ours),
        "the earlier handoff was accepted after revocation"
    );
    assert_eq!(sent_back_for(&h, ours), [reference]);
    let answer = scope_answer(&h, item);
    assert!(one_batch(&mut h, ours, "The report is available.", vec![answer]));
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
    h.check();
}

#[test]
fn revoking_a_reservation_revives_the_wait_in_its_pending_batch() {
    revoked_reservation(false);
}

#[test]
fn a_wait_is_due_after_its_acknowledged_reservation_is_revoked_and_redelivered() {
    revoked_reservation(true);
}

#[test]
fn a_reservation_ended_in_its_own_batch_gives_no_wait_progress() {
    use work::remark::Reservation::{NoLongerReserved, ProjectRule};

    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, _) = ask_the_owner(&mut h, top);
    let reference = reference_of(&h, ours, "scope");
    assert!(one_batch(
        &mut h,
        ours,
        "Record the handoff and its end.",
        vec![
            reservation(item, "scope", 1, ProjectRule, WORDS),
            reservation(item, "scope", 1, NoLongerReserved, "The decision is delegated."),
        ],
    ));
    let records = &h.d().work(ours).unwrap().work.records;
    assert!(records.dispositions_since(decide::Seq(0)).is_empty());
    deals_with_everything(&mut h, ours);
    assert_eq!(sent_back_for(&h, ours), [reference]);
}

#[test]
fn a_mixed_return_acknowledges_a_reservation_and_requires_an_ordinary_answer() {
    use driver::batch::{BatchRefused, Refusal};
    use engine::{Refused, remark::NoRemark};
    use work::remark::Reservation::ProjectRule;

    let (mut h, top, ours) = reservation_trial(project_architect(true), asking());
    h.hands_in(ours, &[]);
    let (item, work) = h.add(under(top, "Two decisions", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", true), question("timing", true)];
    h.returns(work, came);

    let scope = version_of(&h, work, "scope");
    let timing = version_of(&h, work, "timing");
    let original_scope = reference_of(&h, ours, "scope");
    let reference = reference_of(&h, ours, "timing");
    let mark = reservation(item, "scope", scope, ProjectRule, WORDS);
    let note = remark_on(item, "timing", timing, "I recommend the first option.");
    assert!(one_batch(
        &mut h,
        ours,
        "Hand off scope and advise on timing.",
        vec![mark, note]
    ));
    deals_with_everything(&mut h, ours);
    assert_eq!(sent_back_for(&h, ours), [reference]);
    assert!(one_batch(
        &mut h,
        ours,
        "Answer the timing question.",
        vec![BatchAct::Answer {
            item: Named::Item(item),
            question: "timing".into(),
            version: timing,
            option: 1,
        }]
    ));
    let todos = deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
    assert!(rounds(&todos).iter().all(|(work, ..)| *work != ours));
    let kept = h.d().work(work).unwrap();
    assert!(
        decide::questions::question(&kept.work.records, "scope", None)
            .unwrap()
            .unanswered()
    );

    let mut revised = question("scope", true);
    let Question::Asked { ask, .. } = &mut revised else {
        panic!("the asking cell revises its question");
    };
    *ask = "Which way for the revised scope?".to_string();
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![revised];
    h.returns(work, came);
    let revised_scope = entries(&h, ours, "owner_waits")
        .last()
        .and_then(|entry| entry.lines().next())
        .expect("K1 was told of the revised question")
        .to_string();
    assert_ne!(revised_scope, original_scope);
    let latest = version_of(&h, work, "scope");
    assert!(latest > scope);
    let remarks = h.d().work(work).unwrap().work.remarks.clone();
    let call = asks_a_batch(&mut h, ours);
    let batch = h.act_batch(
        ours,
        call,
        "Try to hand over the revised scope.",
        vec![
            reservation(item, "scope", latest, ProjectRule, WORDS),
            reservation(item, "scope", scope, ProjectRule, WORDS),
            reservation(item, "scope", latest, ProjectRule, " "),
        ],
    );
    let [stale, empty] = batch.refused.as_slice() else {
        panic!("the old version and the empty reason must both be refused: {batch:?}");
    };
    assert!(
        matches!(
            stale,
            Refusal {
                at: Some(1),
                why: BatchRefused::Failed(driver::Failed::Refused {
                    refused: Refused::NoRemark(NoRemark::NotTheLatest { question, version, latest: Some(current) }),
                    ..
                }),
            } if question == "scope" && *version == scope && *current == latest
        ),
        "{stale:?}"
    );
    assert!(
        matches!(
            empty,
            Refusal {
                at: Some(2),
                why: BatchRefused::Failed(driver::Failed::Refused {
                    refused: Refused::NoRemark(NoRemark::Empty),
                    ..
                }),
            }
        ),
        "{empty:?}"
    );
    assert_eq!(h.d().work(work).unwrap().work.remarks, remarks);
    deals_with_everything(&mut h, ours);
    assert_eq!(sent_back_for(&h, ours), [revised_scope]);
    h.check();
}

// A wait whose item is cancelled before the return is taken no longer stands, though no verified disposition of it was
// made: the return that names the waits is taken. Fails where a wait that is gone is sent back for.
#[test]
fn a_return_that_deals_with_a_wait_that_is_gone_is_taken() {
    let (mut h, ours, item, _) = three_questions_asked();
    assert!(one_batch(&mut h, ours, "It is not wanted.", vec![cancelling(item)]));
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
}

// The cell that asked the questions answers one of them and withdraws the others, as the architect's round goes on: the
// waits are gone, the return that names them is taken. Fails where a withdrawn question's wait is sent back for.
#[test]
fn a_return_that_deals_with_waits_whose_questions_were_withdrawn_is_taken() {
    let (mut h, ours, item, work) = three_questions_asked();
    let version = version_of(&h, work, "other");
    h.on(
        work,
        Event::Answer {
            question: "other".to_string(),
            version,
            option: 1,
            why: None,
        },
    );
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = ["scope", "timing"]
        .map(|name| Question::Withdrawn {
            name: name.to_string(),
            why: "It no longer matters.".to_string(),
        })
        .to_vec();
    h.returns(work, came);
    assert!(waits_on_owner(&h, work).is_empty(), "{item}'s work waits for no one");
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
}

// Whether a wait stands is not known while its work's cell runs, as the check of a delivered wait says: the return that
// names the waits is taken, not sent back on an unknown. Fails where a wait is sent back for while its cell runs.
#[test]
fn a_return_that_deals_with_waits_of_a_work_whose_cell_runs_is_taken() {
    let (mut h, ours, _, work) = three_questions_asked();
    let version = version_of(&h, work, "other");
    let todos = h.on(
        work,
        Event::Answer {
            question: "other".to_string(),
            version,
            option: 1,
            why: None,
        },
    );
    assert_eq!(rounds(&todos), [(work, "write".to_string(), 1)]);
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
}

// With the architects not answering, the waits are the owner's and no act of the run could clear one or explain it: a
// return that names the waits, given before the switch was turned off, is taken, and the work does not stop. Fails where
// it is sent back for waits that nothing the architect does can end.
#[test]
fn a_return_that_deals_with_waits_after_the_switch_was_turned_off_is_taken() {
    let (mut h, ours, ..) = three_questions_asked();
    h.set_architect_answers(false);
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
}

// A return sent back for a wait that stands again and again reaches the limit of returns of one run, and the work waits
// for the owner to let it go on: it is not sent back without end. Fails where the work goes round past the limit.
#[test]
fn a_return_sent_back_for_a_standing_wait_again_and_again_stops_the_work_at_the_limit_of_returns() {
    let (mut h, ours, ..) = three_questions_asked();
    for number in [2, 3, 4] {
        let todos = deals_with_everything(&mut h, ours);
        assert_eq!(rounds(&todos), [(ours, "K1".to_string(), number)]);
        assert!(!sent_back_for(&h, ours).is_empty());
    }
    let todos = deals_with_everything(&mut h, ours);
    let calls = (todos.iter())
        .filter(|todo| matches!(todo.effect, Effect::Halt { .. }))
        .count();
    assert_eq!(calls, 1, "the limit of returns was not reached: {todos:?}");
    assert!(
        waits_on_owner(&h, ours)
            .iter()
            .any(|wait| matches!(wait.ends, driver::owner::Ends::GoOn { .. })),
        "the work waits for the owner to let it go on"
    );
}

#[test]
fn a_return_limit_lists_only_waits_still_due() {
    let (mut h, ours, item, work) = three_questions_asked();
    let timing = remark_on(item, "timing", version_of(&h, work, "timing"), WORDS);
    assert!(one_batch(&mut h, ours, "Explain the owner decision.", vec![timing]));
    let scope = reference_of(&h, ours, "scope");
    let other = reference_of(&h, ours, "other");
    deals_with_everything(&mut h, ours);
    let (run, _, round, historical) = h.round(ours);
    let mut both = [scope.clone(), other.clone()];
    both.sort();
    assert_eq!(sent_back_for(&h, ours), both);
    let version = version_of(&h, work, "scope");
    h.on(
        work,
        Event::Answer {
            question: "scope".into(),
            version,
            option: 1,
            why: None,
        },
    );
    // The answer runs the asking cell. Its other questions stand again once that round ends.
    h.hands_in(work, &[]);
    assert!(
        waits_on_owner(&h, work)
            .iter()
            .any(|wait| matches!(&wait.ends, driver::owner::Ends::Answer { question, .. } if question == "other"))
    );
    for _ in 0..2 {
        deals_with_everything(&mut h, ours);
    }
    let at_limit = deals_with_everything(&mut h, ours);
    assert!(
        !at_limit
            .iter()
            .any(|todo| todo.work == ours && matches!(todo.effect, Effect::Round { .. })),
        "{at_limit:?}"
    );
    let waits = waits_on_owner(&h, ours);
    let detail = &waits
        .iter()
        .find(|wait| matches!(wait.ends, driver::owner::Ends::GoOn { .. }))
        .unwrap()
        .why;
    assert!(
        detail.contains(&other) && detail.contains("ordinary remark"),
        "{detail}"
    );
    assert!(!detail.contains(&scope), "{detail}");
    let saved = h.d().work(ours).unwrap().work.given.get(&(run, round)).unwrap();
    assert_eq!(saved, &historical);
}

#[test]
fn a_return_limit_names_waits_whose_source_is_now_at_fault() {
    let mut architect = project_architect(true);
    architect
        .cells
        .iter_mut()
        .find(|cell| cell.id.as_str() == "K1")
        .unwrap()
        .returns = 1;
    let (mut h, top, ours) = reservation_trial(architect, asking());
    h.hands_in(ours, &[]);
    let (item, _) = ask_the_owner(&mut h, top);
    let work = h.d().work_of_item(item).unwrap();
    let scope = reference_of(&h, ours, "scope");
    deals_with_everything(&mut h, ours);
    let (run, _, round, historical) = h.round(ours);
    assert!(sent_back_for(&h, ours).contains(&scope));
    deals_with_everything(&mut h, ours);
    h.check();
    super::attention::at_fault(&mut h, work);
    let waits = waits_on_owner(&h, ours);
    let detail = &waits
        .iter()
        .find(|wait| matches!(wait.ends, driver::owner::Ends::GoOn { .. }))
        .expect("the architect is still at its return limit")
        .why;
    assert!(
        detail.contains(&format!("Current status unknown: {scope}.")),
        "{detail}"
    );
    let saved = h.d().work(ours).unwrap().work.given.get(&(run, round)).unwrap();
    assert_eq!(saved, &historical);
    h.check();
}

#[test]
fn a_leaves_limit_names_the_wait_the_architect_left_and_new_input_runs_it() {
    let (mut h, top, ours) = with_project_architect();
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    let (item, _) = ask_the_owner(&mut h, top);
    let reference = reference_of(&h, ours, "scope");

    for _ in 0..3 {
        h.returns(ours, Came::works(Vec::new(), Vec::new()));
    }
    assert!(matches!(h.decision(ours), Decision::Wait { on, .. }
        if on.iter().any(|wait| matches!(wait, Waited::Left { .. }))));
    let [wait] = waits_on_owner(&h, ours)
        .try_into()
        .expect("the limit waits on the owner");
    let driver::owner::Waiting { why, .. } = wait;
    assert!(why.contains(&reference) && why.contains("ordinary remark"), "{why}");

    let work = h.d().work_of_item(item).unwrap();
    message_to_architect(&mut h, work, "Here is new information about the question.");
    assert_eq!(h.round(ours).1, "K1");
}

#[test]
fn a_calls_limit_names_the_wait_the_architect_can_still_answer() {
    let mut h = H::with_slots(vec![architect_flow(true, Some(2)), asking()], SLOTS);
    let (top, ours) = start_architect(&mut h);
    h.set_architect_answers(true);
    h.hands_in(ours, &[]);
    ask_the_owner(&mut h, top);
    let reference = reference_of(&h, ours, "scope");

    for _ in 0..2 {
        let [call] = architect_calls(&mut h, ours, vec![tool("look")]).try_into().unwrap();
        h.answer(ours, call);
    }
    assert!(matches!(h.decision(ours), Decision::Wait { on, .. }
        if on.iter().any(|wait| matches!(wait, Waited::Calls { .. }))));
    let [wait] = waits_on_owner(&h, ours)
        .try_into()
        .expect("the limit waits on the owner");
    let driver::owner::Waiting { why, .. } = wait;
    assert!(why.contains(&reference) && why.contains("needs an answer"), "{why}");
}

// The check names no block: where the flow gives the block of waits another name, a return that names it is sent back
// for the wait that stands all the same. Fails where the check finds the waits by the block's name.
#[test]
fn the_check_of_standing_waits_holds_where_the_flow_names_the_block_of_waits_otherwise() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/architect");
    let mut source = flow::read(&dir).expect("the architect's flow is read");
    let data = "../data/owner_waits.toml";
    let file = source.files.remove(data).expect("the block's file");
    source.files.insert("../data/pending_waits.toml".to_string(), file);
    source.flow = source.flow.replace("\"owner_waits\"", "\"pending_waits\"");
    for text in source.cells.values_mut().chain(source.files.values_mut()) {
        if !text.contains("from = \"owner_waits\"") {
            *text = text.replace("owner_waits", "pending_waits");
        }
    }
    let (mut h, ours, ..) = three_questions_asked_in(compile_architect(&source));
    let standing = references_of_all(&h, ours, "pending_waits");
    assert_eq!(standing.len(), 3);

    deals_with_everything(&mut h, ours);
    assert_eq!(sent_back_by(&h, ours, "pending_waits"), standing);
}

/// The architect's flow where K1 watches the block of waits and the talks as one group, `to_answer`, and no longer by
/// the name of either.
fn architect_watching_a_group() -> flow::Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/architect");
    let mut source = flow::read(&dir).expect("the architect's flow is read");
    assert!(source.flow.contains("\n[limits]\n"), "the flow writes its limits");
    source.flow = source.flow.replace(
        "\n[limits]\n",
        "\n[groups]\nto_answer = [\"owner_waits\", \"talks\"]\n\n[limits]\n",
    );
    let k1 = source.cells.get_mut("K1").expect("K1 has a file");
    assert!(k1.contains("\"owner_waits\", \"talks\""), "K1 watches both");
    *k1 = k1
        .replace("\"owner_waits\", \"talks\"", "\"to_answer\"")
        .lines()
        .filter(|line| !line.starts_with("owner_waits = \"\"\""))
        .map(|line| match line.starts_with("talks = \"\"\"") {
            true => line.replacen("talks", "to_answer", 1),
            false => line.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    compile_architect(&source)
}

// A return that names a group of the flow that holds the block of waits as dealt with is sent back for the waits that
// stand by the group's name, as it named the block, and the next return that leaves the group out is not held to it: the
// block of waits is not among what that return dealt with, so its entries are not marked dealt with. Fails where the
// sent-back names the block of waits and not the group, so that the name is carried into the next return and the waits
// are marked dealt with though they stand.
#[test]
fn a_return_that_names_a_group_of_the_block_of_waits_is_sent_back_by_the_groups_name_and_the_next_is_not_held_to_it() {
    let (mut h, ours, ..) = three_questions_asked_in(architect_watching_a_group());
    let standing = references_of_all(&h, ours, "owner_waits");
    assert_eq!(standing.len(), 3);
    let (run, ..) = h.round(ours);
    let kept = h.d().work(ours).expect("the architect's work");
    let others: Vec<BlockId> = (kept.work.records.started_of(run))
        .expect("the run's start")
        .basis
        .keys()
        .filter(|name| !["owner_waits", "talks"].contains(&name.as_str()))
        .cloned()
        .collect();
    assert!(!others.is_empty(), "the round was given blocks besides the group's");

    h.returns(ours, Came::works(vec![block("to_answer")], Vec::new()));
    assert_eq!(sent_back_by(&h, ours, "to_answer"), standing);

    h.returns(ours, Came::works(others, Vec::new()));
    assert!(was_taken(&h, ours));
    let records = &h.d().work(ours).expect("the architect's work").work.records;
    let finished = records.finished.last().expect("the run finished");
    assert!(
        !finished
            .dealt_with
            .iter()
            .flatten()
            .any(|name| name.as_str() == "owner_waits"),
        "the run dealt with the waits that stand: {finished:?}"
    );
}

/// An hour, in the milliseconds of the driver's clock.
const HOUR: u64 = 3_600_000;

/// The entry that tells the items on hold, as the repository's file of the record gives it, each item put on hold
/// itself said as given.
fn holds(said: &[String]) -> String {
    format!(
        "Items of the project are on hold; look again at whether each should stay so, as the policy stands: {}",
        said.join(" ")
    )
}

// The owner puts an item of the project on hold, and the item under it is on hold with it: the architect is told
// nothing as they are put on hold, and as the next review of the holds begins, four hours on from the start of the
// clock as its work has put no policy in force, it is told which item was put on hold, by whom and why, and which item
// is on hold with it; the driver asks to be told that time. A policy put in force begins a review at once, and the next
// one four hours after it. Once the hold is lifted, a review that begins tells nothing. Fails where the holds are told
// as the item is put on hold, before or not at the review's time, not as a policy is put in force, or once no item is
// on hold.
#[test]
fn the_items_on_hold_are_told_at_each_review_and_as_a_policy_is_put_in_force() {
    let (mut h, top, ours) = with_project_architect();
    let (a, _) = h.add(under(top, "a", "plain"));
    let (b, _) = h.add(NewItem {
        under: vec![a],
        ..new_item("b", &[], "plain")
    });
    // The architect deals with the entries of the two adds first, so that the round that the holds run below is theirs.
    h.tick(Time(h.clock + 10 * 60 * 1000), None);
    assert_eq!(h.round(ours).1, "K1", "the adds run the architect");
    h.hands_in(ours, &[]);
    let reason = "Not before the release.";
    let before = told(&h, ours).len();
    h.change(a, store::ItemChange::Hold(Some(reason.to_string())));
    assert_eq!(
        told(&h, ours).len(),
        before,
        "nothing is told as the item is put on hold"
    );
    let review = Time((h.clock / (4 * HOUR) + 1) * (4 * HOUR));
    h.tick(Time(review.0 - 1), None);
    assert_eq!(told(&h, ours).len(), before, "no review has begun");
    assert_eq!(
        h.d().wake().map(|wake| wake.at),
        Some(review),
        "the driver asks to be told the time the review begins"
    );
    h.tick(review, None);
    let said = holds(&[format!(
        "{a} \"a\" was put on hold by the owner. Why: {reason} On hold with it, as only items on hold of their project depend on them: \
         {b} \"b\"."
    )]);
    assert_eq!(
        told(&h, ours)[before..],
        *std::slice::from_ref(&said),
        "the review tells the holds"
    );
    // The architect, run by the entry once K1 has gathered it for ten minutes, as every entry of what happened is,
    // asks for a change of the policy and drafts it; the owner says to follow the draft, and the engine puts it in force.
    h.tick(Time(review.0 + 10 * 60 * 1000), None);
    assert_eq!(h.round(ours).1, "K1", "the entry runs the architect");
    h.hands_in(ours, &[("policy_change", None)]);
    assert_eq!(h.round(ours).1, "P1");
    h.hands_in(ours, &[("policy_draft", None)]);
    let follow = Event::Answer {
        question: "follow".to_string(),
        version: 1,
        option: 1,
        why: None,
    };
    h.on(ours, follow);
    assert_eq!(h.round(ours).1, "P2", "the owner's answer puts the draft in force");
    h.hands_in(ours, &[("policy", None)]);
    let in_force = h.clock;
    assert_eq!(
        told(&h, ours)[before..],
        [said.clone(), said.clone()],
        "a policy put in force begins a review"
    );
    h.tick(Time(in_force + 4 * HOUR - 1), None);
    assert_eq!(
        told(&h, ours).len(),
        before + 2,
        "the next review counts from the policy"
    );
    h.tick(Time(in_force + 4 * HOUR), None);
    assert_eq!(
        told(&h, ours)[before..],
        [said.clone(), said.clone(), said],
        "the next review"
    );
    h.change(a, store::ItemChange::Hold(None));
    h.tick(Time(in_force + 8 * HOUR), None);
    assert_eq!(told(&h, ours).len(), before + 3, "no item is on hold");
}

pub(super) fn message_to_architect(h: &mut H, work: WorkNumber, text: &str) {
    h.on(
        work,
        Event::Talked {
            to: work::talk::Who::Architect,
            who: work::talk::Who::Owner,
            after: 0,
            text: text.to_owned(),
        },
    );
}

fn answer_in_talk(item: ItemNumber, after: u64) -> BatchAct {
    BatchAct::Talk {
        to: work::talk::Who::Owner,
        item: Named::Item(item),
        after,
        text: "The checks I received are in the plan.".into(),
        wait: None,
    }
}

// Put all owner messages in the same first slice by starting the architect after they arrive.
pub(super) fn before_messages() -> (H, ItemNumber, WorkNumber) {
    let mut h = H::with_slots(vec![project_architect(true), plain()], SLOTS);
    let (top, ours) = h.add(NewItem {
        root: true,
        ..new_item("the architect", &[], "architect")
    });
    (h, top, ours)
}

pub(super) fn start_with_messages(h: &mut H, ours: WorkNumber) {
    h.let_on(ours);
    h.hands_in(ours, &[("place", None)]);
    h.hands_in(ours, &[]);
    assert_eq!(h.round(ours).1, "K1");
}

// Design document `data-and-context`, 45: the owner's message to the architect said while K1's round is under way is
// put into that round, and does not wait for K1's next round. Fails where `talks` reaches only the next round.
#[test]
fn an_owner_message_to_the_architect_is_put_into_k1_s_round_under_way() {
    let (mut h, top, ours) = before_messages();
    let (_, work) = h.add(under(top, "Check the premises", "plain"));
    message_to_architect(&mut h, work, "One");
    start_with_messages(&mut h, ours);
    let (run, ..) = h.round(ours);
    let todos = h.on(
        work,
        Event::Talked {
            to: work::talk::Who::Architect,
            who: work::talk::Who::Owner,
            after: 0,
            text: "Two".to_owned(),
        },
    );
    let (to, telling) = (todos.iter())
        .find_map(|todo| match &todo.effect {
            Effect::Tell { run, telling } if todo.work == ours => Some((*run, telling.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("K1's round under way is told nothing: {todos:?}"));
    assert_eq!((to, telling.block.as_str()), (run, "talks"));
    // The entry names the message; the service puts the message under its header in its place as it tells the round,
    // as it does for a round given the entry (`talk_message`).
    assert!(telling.entry.contains("message 2"), "{}", telling.entry);
}

#[test]
fn a_committed_answer_covers_only_the_owner_messages_given_before_the_call() {
    let (mut h, top, ours) = before_messages();
    let (item, work) = h.add(under(top, "Check the premises", "plain"));
    for name in ["One", "Two", "Three", "Four"] {
        message_to_architect(&mut h, work, name);
    }
    start_with_messages(&mut h, ours);
    let delivered = architect_input(&h, ours, "talks");
    assert!(delivered.contains("message 3"), "{delivered}");
    let call = asks_a_batch(&mut h, ours);
    message_to_architect(&mut h, work, "Five");
    let batch = h.act_batch(ours, call, "Answer the first three.", vec![answer_in_talk(item, 5)]);
    assert!(batch.made(), "{batch:?}");
    assert_eq!(h.d().work(work).unwrap().work.talked.last().unwrap().after, 3);
    h.restart();
    let consume = || Came::works(vec![block("talks")], Vec::new());
    h.returns(ours, consume());
    assert!(was_taken(&h, ours), "a committed answer survives restart");
    assert!(architect_input(&h, ours, "talks").contains("message 5"));
    h.returns(ours, consume());
    let (.., given) = h.round(ours);
    assert!(
        matches!(&given, Given::SentBack(unmet) if unmet.iter().filter(|u| u.key() == "owner_message").count() == 2),
        "{given:?}"
    );
}

#[test]
fn answering_one_item_leaves_the_other_items_owner_message_due() {
    let (mut h, top, ours) = before_messages();
    let (item, a) = h.add(under(top, "A", "plain"));
    let (other, b) = h.add(under(top, "B", "plain"));
    message_to_architect(&mut h, a, "First?");
    message_to_architect(&mut h, b, "Second?");
    start_with_messages(&mut h, ours);
    assert!(architect_input(&h, ours, "talks").contains(&other.to_string()));
    assert!(one_batch(&mut h, ours, "Answer A.", vec![answer_in_talk(item, 1)]));
    deals_with_everything(&mut h, ours);
    assert!(
        !was_taken(&h, ours),
        "B has the same message number but is owed its own answer"
    );
    let (.., given) = h.round(ours);
    assert!(
        matches!(&given, Given::SentBack(unmet) if unmet.iter().filter(|u| u.key() == "owner_message").count() == 1),
        "{given:?}"
    );
    assert!(one_batch(&mut h, ours, "Answer B.", vec![answer_in_talk(other, 1)]));
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
}

#[test]
fn an_exchange_between_two_works_stops_despite_new_tool_results_and_new_messages() {
    let mut h = H::with_slots(vec![keeper(), super::starting::speaking(true)], SLOTS);
    // The calls of the exchange are each of a kind other tests check after it; here where the exchange ends is checked,
    // and the harness checks all the store holds as the test ends.
    h.checking = false;
    let (top, ours) = h.add(root(PROJECT));
    let (item, work) = h.add_let_on(NewItem {
        writes: vec![first_write("request", None)],
        ..under(top, "Check the greeting", "spoken")
    });
    // A new request reaches the writer while it has the result of its send.
    // The writer can consume only the request it already had.
    for n in 1..=3 {
        h.returns(work, Came::asks(vec![tool(driver::entries::CONVERSATION)]));
        let send = h
            .d()
            .work(work)
            .unwrap()
            .work
            .records
            .halted
            .last()
            .expect("a messages call")
            .halt;
        h.send_to_architect(work, send, format!("Result {n}."));
        if n == 1 {
            h.let_on(ours);
        }
        assert_eq!(entries(&h, ours, "talks").len(), n);
        let call = asks_a_batch(&mut h, ours);
        let batch = h.act_batch(
            ours,
            call,
            "Request a follow-up.",
            vec![BatchAct::Talk {
                to: work::talk::Who::Line("main".into()),
                item: Named::Item(item),
                after: 0,
                text: format!("Follow-up {n}."),
                wait: None,
            }],
        );
        assert!(batch.made(), "{batch:?}");
        h.hands_in(ours, &[]);
        if n == 1 {
            h.returns(work, Came::works(vec!["request".into()], vec![handed("text", None)]));
        } else {
            h.returns(work, Came::works(vec!["main_agent_messages".into()], Vec::new()));
        }
    }
    h.checking = true;
    let decision = h.decision(work);
    assert!(
        matches!(decision, Decision::Wait { .. }),
        "a third delivery began: {decision:?}"
    );
    let stopped = format!("{decision:?}");
    for term in ["Exchange", "architect", "main", "runs: 2"] {
        assert!(stopped.contains(term), "{stopped}");
    }
    assert_eq!(h.d().work(work).unwrap().work.talked.len(), 6);
    assert_eq!(entries(&h, ours, "talks").len(), 3);
}

/// What the second round of the work's writer goes over as it returns: the works gone over and how often a value joined
/// or left the lists of the histories. `between` is done after the first round, which is sent back; the work is then
/// merged.
fn second_round(h: &mut H, target: WorkNumber, title: &str, between: impl FnOnce(&mut H)) -> (u64, usize) {
    let merged = || support::hands_in(&[("merged", None)]);
    // A round sent back comes first, so that every reader of the changed works has taken in what ended, and what
    // the returned round goes over is what a step costs, not what was added since a reader last looked. The round
    // measured is the next one, which begins after it.
    super::judged::ends(h, target, 3_000, 10, merged());
    between(h);
    // The rounds are read before the counts: the harness finds them by going over every work.
    let (run, cell, number, _) = h.round(target);
    // The architect is told of agents' rounds alone, so only the return of one judges a round.
    assert_eq!((cell.as_str(), number), ("write", 2), "the {title} work");
    let spent = h.spent();
    // Main's index is read only where the architect's look or a reader asks for it, so it takes in what changed
    // since it was last asked: it is asked here, as a reader would.
    h.d().known_of(PROJECT);
    let (visited, values) = (h.d().works_visited(), h.d().history_values_read());
    assert!(values > 0, "the rounds before it have been taken into the history");
    h.on(
        target,
        Event::Returned {
            run,
            came: support::hands_in(&[("text", None)]),
            spent,
        },
    );
    let gone_over = (h.d().works_visited() - visited, h.d().history_values_read() - values);
    assert!(
        gone_over.0 > 0,
        "the returned round of the {title} work goes over works"
    );
    // The merge ends the work. Let go of what it held, so that nothing more happens to it.
    let (run, ..) = h.round(target);
    let spent = h.spent();
    let todos = h.on(
        target,
        Event::Returned {
            run,
            came: merged(),
            spent,
        },
    );
    h.released(todos);
    gone_over
}

/// What a returned round of an agent goes over where its project's architect watches the rounds past their lines: the
/// works gone over and the values of the histories read. Three works of one kind are added in one history. The first
/// runs and ends with no work ended before it. The third begins its first round, then the second runs whole and ends,
/// and only then does the third end that round and go on to its returned round: two works have ended, one of them
/// between the third's rounds. The counts are those of the first and of the third.
fn returned_before_and_after_two_end() -> [(u64, usize); 2] {
    let mut h = H::with_policy(vec![keeper(), plain(), asking()], SLOTS, Some(super::judged::policy));
    h.checking = false;
    let (top, _, _) = architect(&mut h);
    let begun = |h: &mut H, title: &str| {
        let (_, target) = h.add(under(top, title, "plain"));
        h.let_on(target);
        target
    };
    let first = begun(&mut h, "first");
    let none = second_round(&mut h, first, "first", |_| ());
    let third = begun(&mut h, "third");
    let second = begun(&mut h, "second");
    second_round(&mut h, second, "second", |_| ());
    [none, second_round(&mut h, third, "third", |_| ())]
}

#[test]
fn a_returned_round_judged_against_its_flow_reads_no_value_of_the_works_ended_between_its_rounds() {
    let [none, two] = returned_before_and_after_two_end();
    // Nothing is gone over for the works that ended, and no value more is read.
    assert_eq!(two, none);
}

// Settings put in force that say nothing a judgment reads, as a project's slots, leave the judgments as they were: the
// next returned round reads as many values of the histories as one before them did. Fails where the settings have every
// work's rounds taken in and judged again.
#[test]
fn a_returned_round_reads_no_value_more_after_the_slots_were_changed_in_the_settings() {
    let mut h = H::with_policy(vec![keeper(), plain(), asking()], SLOTS, Some(super::judged::policy));
    h.checking = false;
    let (top, _, _) = architect(&mut h);
    let mut read = |title: &str, between: fn(&mut H)| {
        let (_, target) = h.add(under(top, title, "plain"));
        h.let_on(target);
        second_round(&mut h, target, title, between).1
    };
    let before = read("first", |_| ());
    let after = read("second", |h| {
        let now = h.now();
        let applied = driver::Applied {
            text: "more slots".to_string(),
            policy: Some(super::judged::policy()),
            slots: slots_of(SLOTS + 1),
            children: None,
            root_level: None,
            run_pages: Default::default(),
        };
        let driver = h.driver.as_mut().expect("the driver is open");
        // The works that ended are at rest, as they are in an engine that has gone on.
        driver.rest_with(0);
        driver
            .apply_settings(now, applied)
            .expect("the settings are put in force");
    });
    assert_eq!(after, before);
}

/// The least architect that is told of waits: a root flow of one cell that watches them and what is said to it, so that
/// a test of what a remark awaits stays within the time one test may take, which the architect's own flow does not
/// leave it.
fn waiting_architect() -> flow::Compiled {
    waiting_on(false)
}

/// [`waiting_architect`], and where `happened` is set, told what happened as well, gathered as the architect's own flow
/// gathers it, so that no round begins for it alone.
fn waiting_on(happened: bool) -> flow::Compiled {
    let flow = r#"
        name = "waiting"
        root = true
        order = ["keep"]
        data = ["owner_waits", "talks", "architects"]
        [limits]
        runs = 8
        returns = 8
        calls = 8
        leaves = 3
    "#;
    let mut parts = vec![
        ("lines/main.toml", ""),
        ("blocks/kept.toml", "shown = true\n"),
        (
            "../data/owner_waits.toml",
            include_str!("../../../../../flow/data/owner_waits.toml"),
        ),
        (
            "../data/talks.toml",
            include_str!("../../../../../flow/data/talks.toml"),
        ),
        (
            "../data/architects.toml",
            include_str!("../../../../../flow/data/architects.toml"),
        ),
        RUNNING_BLOCK,
    ];
    let mut flow = flow.to_string();
    let mut keep = r#"
        title = "Keep the items"
        kind = "agent"
        line = "main"
        task = "Keep the items."
        watches = ["owner_waits", "talks", "architects"]
        outputs = ["kept"]

        [kinds]
        owner_waits = { new_entries = 20 }
        talks = { latest_entries = 20 }
        architects = { latest_entries = 20 }
    "#
    .to_string();
    if happened {
        parts.push((
            "../data/happened.toml",
            include_str!("../../../../../flow/data/happened.toml"),
        ));
        flow = flow.replace(r#""architects"]"#, r#""architects", "happened"]"#);
        keep = keep.replace(r#""architects"]"#, r#""architects", "happened"]"#);
        keep.push_str(
            "happened = { new_entries = 100 }\n[gathers]\ndata = [\"happened\"]\nwait = \"10m\"\nversions = 20\n",
        );
    }
    let source = Source {
        flow,
        cells: test_support::texts(&[("keep", &keep)]),
        files: test_support::texts(&parts),
    };
    compile_architect(&source)
}

/// The root of the project of this name, on [`waiting_architect`].
fn waiting_root(project: &str) -> NewItem {
    NewItem {
        root: true,
        project: project.to_string(),
        ..new_item("the architect", &[], "waiting")
    }
}

/// The architect, told of one wait it may end itself: a work of its project asks the question `scope`. The
/// architect's work, the item and its work are given, with a second item of the project that asks nothing.
fn one_question_asked() -> (H, WorkNumber, ItemNumber, WorkNumber, ItemNumber, WorkNumber) {
    one_question_asked_of(waiting_architect())
}

fn one_question_asked_of(architect: flow::Compiled) -> (H, WorkNumber, ItemNumber, WorkNumber, ItemNumber, WorkNumber) {
    let mut h = H::with_slots(vec![architect, asking()], SLOTS);
    // Each test checks the store once, at its end.
    h.checking = false;
    let (top, ours) = h.add(waiting_root(PROJECT));
    h.let_on(ours);
    h.set_architect_answers(true);
    let (other, other_work) = h.add(under(top, "What is awaited", "asking"));
    let (item, work) = h.add(under(top, "A decision", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", true)];
    h.returns(work, came);
    (h, ours, item, work, other, other_work)
}

fn awaiting(item: ItemNumber, version: u64, awaits: Awaits) -> BatchAct {
    BatchAct::Remark {
        item: Named::Item(item),
        question: "scope".to_string(),
        version,
        text: "I asked for the measurement first.".to_string(),
        reservation: None,
        awaits: Some(awaits),
    }
}

/// The architect marks the question as awaiting this and returns all it was given as dealt with: the return is taken
/// and no further round follows.
fn marks_and_is_done(h: &mut H, ours: WorkNumber, item: ItemNumber, work: WorkNumber, awaits: Awaits) {
    let act = awaiting(item, version_of(h, work, "scope"), awaits);
    assert!(one_batch(h, ours, "I wait for what I asked for.", vec![act]));
    let todos = deals_with_everything(h, ours);
    assert!(was_taken(h, ours));
    assert!(rounds(&todos).iter().all(|(work, ..)| *work != ours), "{todos:?}");
}

// A wait the architect marks as awaiting something counts as dealt with and its return starts no further round, though
// the owner still waits and the architect is still named for it. A message from another party than the awaited one does
// not give the wait again. Fails where the return is sent back, or the architect is run again for the same wait.
#[test]
fn a_wait_marked_as_awaiting_is_dealt_with_and_not_given_again() {
    let (mut h, ours, item, work, ..) = one_question_asked();
    marks_and_is_done(&mut h, ours, item, work, Awaits::Overseer);
    let waits = waits_on_owner(&h, work);
    assert_eq!(waits.len(), 1);
    let kept = h.d().work(work).expect("the work");
    assert_eq!(h.d().architect_for_wait(kept, &waits[0].ends), Some(PROJECT));
    h.tell(PROJECT, "two", "Our item waits for one of yours.");
    assert_eq!(entries(&h, ours, "owner_waits").len(), 1);
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
    h.check();
}

#[test]
fn installing_a_flow_keeps_a_wait_marked_until_the_awaited_item_writes() {
    let (mut h, ours, item, work, other, awaited_work) = one_question_asked();
    marks_and_is_done(&mut h, ours, item, work, Awaits::Item(other.0));

    h.install(vec![waiting_architect(), asking_with_merge_gate(true)]);
    h.open_what_the_start_closed();
    assert_eq!(waits_on_owner(&h, work).len(), 1);
    assert_eq!(entries(&h, ours, "owner_waits").len(), 1);

    h.on(
        awaited_work,
        Event::Talked {
            who: work::talk::Who::Line("main".into()),
            to: work::talk::Who::Architect,
            text: "Here is the measurement.".into(),
            after: 0,
        },
    );
    assert_eq!(entries(&h, ours, "owner_waits").len(), 2);
}

// What a wait awaits gives it again: the overseer's words, another project's architect's, the awaited item's line
// writing, and the item's end. The wait given again is to be answered or marked again: a new remark sets it aside with
// nothing sent, which the overseer's case shows, and naming it with no act is sent back, which the others show. Each
// test fails where the wait is not given again, or is let through with no act. They are apart so that each stays within
// the time one test may take.
fn given_again(awaited: &str) {
    let asked = one_question_asked_of(waiting_on(awaited == "end"));
    let (mut h, ours, item, work, other, other_work) = asked;
    let awaits = match awaited {
        "overseer" => Awaits::Overseer,
        "project" => {
            h.add(waiting_root("two"));
            Awaits::Project("two".to_string())
        }
        _ => Awaits::Item(other.0),
    };
    marks_and_is_done(&mut h, ours, item, work, awaits.clone());
    match awaited {
        "overseer" => {
            let by = Actor::Session("overseer".to_string());
            let sayer = driver::entries::Sayer::Overseer { by: &by, after: 0 };
            h.told(PROJECT, sayer, "Here is the measurement.").expect("told");
        }
        "project" => {
            h.tell(PROJECT, "two", "Here is the measurement.");
        }
        "line" => {
            let written = Event::Talked {
                who: work::talk::Who::Line("main".into()),
                to: work::talk::Who::Architect,
                text: "Here is the measurement.".into(),
                after: 0,
            };
            h.on(other_work, written);
        }
        _ => {
            h.changes_by(vec![(other, Asked::Cancel)], "Measured already.", &Actor::Owner);
            // The item ends once the round of it under way has stopped.
            h.stops(other_work);
        }
    }
    assert_eq!(entries(&h, ours, "owner_waits").len(), 2);
    if awaited == "end" {
        let told = architect_input_of(&h, ours, "keep", "happened");
        assert!(told.contains("was cancelled by the owner"), "{told}");
    }
    let scope = reference_of(&h, ours, "scope");
    // The message or the end and the wait are given to one round.
    if awaited == "overseer" {
        marks_and_is_done(&mut h, ours, item, work, awaits);
    } else {
        deals_with_everything(&mut h, ours);
        assert_eq!(sent_back_kinds(&h, ours, "owner_waits"), [("wait_answerable", scope)]);
    }
    h.check();
}

#[test]
fn a_wait_is_given_again_once_the_overseer_writes() {
    given_again("overseer");
}

#[test]
fn a_wait_is_given_again_once_the_awaited_architect_writes() {
    given_again("project");
}

#[test]
fn a_wait_is_given_again_once_a_line_of_the_awaited_item_writes() {
    given_again("line");
}

#[test]
fn a_wait_is_given_again_once_the_awaited_item_ends() {
    given_again("end");
}

#[test]
fn ending_an_item_in_the_batch_that_marks_it_awakes_the_new_wait() {
    let (mut h, ours, item, work, old, old_work) = one_question_asked();
    let root = h.d().work(ours).unwrap().head.item;
    let (new, new_work) = h.add(under(root, "The other awaited item", "asking"));

    let reference = format!("{item}/question/");
    let notices = |h: &H| {
        entries(h, ours, "owner_waits")
            .into_iter()
            .filter(|notice| notice.starts_with(&reference))
            .collect::<Vec<_>>()
    };
    marks_and_is_done(&mut h, ours, item, work, Awaits::Item(old.0));
    h.changes_by(vec![(old, Asked::Cancel)], "Measured already.", &Actor::Owner);
    h.stops(old_work);
    assert_eq!(notices(&h).len(), 2);

    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("other_choice", true)];
    h.returns(new_work, came);

    let version = version_of(&h, work, "scope");
    assert!(one_batch(
        &mut h,
        ours,
        "The other item is also done.",
        vec![awaiting(item, version, Awaits::Item(new.0)), cancelling(new)],
    ));
    assert_eq!(h.decision(new_work), Decision::Ended(End::Cancelled));
    let notices = notices(&h);
    assert_eq!(notices.len(), 3, "{notices:?}");
    assert!(
        notices[2].contains(&format!("{new} \"The other awaited item\" ended.")),
        "{notices:?}"
    );
}

#[test]
fn an_awaited_item_reopened_and_ended_in_one_batch_is_told_again() {
    let (mut h, ours, item, work, awaited, awaited_work) = one_question_asked();
    marks_and_is_done(&mut h, ours, item, work, Awaits::Item(awaited.0));
    h.changes_by(vec![(awaited, Asked::Cancel)], "Measured already.", &Actor::Owner);
    let todos = h.stops(awaited_work);
    h.released(todos);
    assert_eq!(entries(&h, ours, "owner_waits").len(), 2);

    assert!(one_batch(
        &mut h,
        ours,
        "Check the cancelled item again.",
        vec![
            BatchAct::Change {
                item: Named::Item(awaited),
                change: Changing::Reopen
            },
            cancelling(awaited)
        ],
    ));
    assert_eq!(h.decision(awaited_work), Decision::Ended(End::Cancelled));
    let notices = entries(&h, ours, "owner_waits");
    assert_eq!(notices.len(), 3, "{notices:?}");
    assert!(
        notices[2].contains(&format!("{awaited} \"What is awaited\" ended.")),
        "{notices:?}"
    );
}

// Both endings arrive before the question can hold the work, but it only needs one notice.
#[test]
fn two_endings_of_one_awaited_item_are_kept_and_notified_once() {
    let (mut h, ours, item, work, awaited, awaited_work) = one_question_ahead_of_the_merge();
    h.tell(PROJECT, "two", "Our item waits for one of yours.");
    assert!(one_batch(
        &mut h,
        ours,
        "Await the item.",
        vec![awaiting(item, 1, Awaits::Item(awaited.0))],
    ));
    deals_with_everything(&mut h, ours);
    assert!(has_round(&h, work));

    h.let_on(awaited_work);
    assert!(has_round(&h, awaited_work));
    h.changes_by(vec![(awaited, Asked::Cancel)], "Set it aside.", &Actor::Owner);
    let todos = h.stops(awaited_work);
    h.released(todos);
    assert_eq!(h.decision(awaited_work), Decision::Ended(End::Cancelled));
    assert_eq!(h.d().work(ours).unwrap().work.wait_wakes.len(), 1);
    h.changes_by(vec![(awaited, Asked::Reopen)], "It is needed.", &Actor::Owner);
    h.let_on(awaited_work);
    h.through(awaited_work);
    assert_eq!(h.decision(awaited_work), Decision::Ended(End::Merged));
    let kept = h.d().work(ours).unwrap();
    assert_eq!(kept.work.wait_wakes.len(), 2, "{:?}", kept.work.wait_wakes);
    assert!(entries(&h, ours, "owner_waits").is_empty());

    h.hands_in(work, &[("checked", None)]);
    let notices = entries(&h, ours, "owner_waits");
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(
        notices[0].contains(&format!("{awaited} \"What is awaited\" ended.")),
        "{notices:?}"
    );
}

// An awaited architect's message sent as an act of its batch gives the wait again too, with the message. Fails where
// the wait is not given again, or is let through with no act.
#[test]
fn a_wait_is_given_again_once_the_awaited_architect_tells_in_a_batch() {
    let (mut h, ours, item, work, ..) = one_question_asked();
    let (_, two) = h.add(waiting_root("two"));
    h.let_on(two);
    h.tell("two", PROJECT, "When will you have it?");
    marks_and_is_done(&mut h, ours, item, work, Awaits::Project("two".to_string()));
    let tell = BatchAct::Tell {
        to: Hearer::Architect(PROJECT.to_string()),
        words: "Here is the measurement.".to_string(),
    };
    assert!(one_batch(&mut h, two, "Answer it.", vec![tell]));
    assert_eq!(entries(&h, ours, "owner_waits").len(), 2);
    let scope = reference_of(&h, ours, "scope");
    deals_with_everything(&mut h, ours);
    assert_eq!(sent_back_kinds(&h, ours, "owner_waits"), [("wait_answerable", scope)]);
    h.check();
}

// The remark that ends a reservation says what is awaited as any other does. Fails where it is taken and what it
// awaits is dropped, so that the return is sent back.
#[test]
fn a_remark_that_ends_a_reservation_says_what_is_awaited() {
    let (mut h, ours, item, work, ..) = one_question_asked();
    let version = version_of(&h, work, "scope");
    let handed = reservation(item, "scope", version, Reservation::ProjectRule, "A rule.");
    assert!(one_batch(&mut h, ours, "Hand it over.", vec![handed]));
    let mut act = awaiting(item, version, Awaits::Overseer);
    if let BatchAct::Remark { reservation, .. } = &mut act {
        *reservation = Some(Reservation::NoLongerReserved);
    }
    assert!(one_batch(&mut h, ours, "I wait for what I asked for.", vec![act]));
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
    h.check();
}

// The question of a hold the architect set is its to answer, so that a remark that says nothing of what is awaited
// leaves the wait due: the return that names it is sent back. Fails where such a remark sets the wait aside.
#[test]
fn a_plain_remark_leaves_the_wait_of_its_own_hold_due() {
    let mut held = asking();
    held.owner_only_questions = vec!["scope".to_string()];
    let mut h = H::with_slots(vec![waiting_architect(), held], SLOTS);
    h.checking = false;
    let (top, ours) = h.add(waiting_root(PROJECT));
    h.let_on(ours);
    h.set_architect_answers(true);
    let (item, work) = h.add(under(top, "A held decision", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", true)];
    h.returns(work, came);
    let hold = BatchAct::Change {
        item: Named::Item(item),
        change: Changing::HoldsBeforeMerge(true),
    };
    assert!(one_batch(&mut h, ours, "Read it before it merges.", vec![hold]));
    let remark = remark_on(item, "scope", version_of(&h, work, "scope"), "I will read it.");
    assert!(one_batch(&mut h, ours, "Say what I will do.", vec![remark]));
    let scope = reference_of(&h, ours, "scope");
    deals_with_everything(&mut h, ours);
    assert_eq!(sent_back_kinds(&h, ours, "owner_waits"), [("wait_answerable", scope)]);
    h.check();
}

/// The architect marks the question, at this version of it, as awaiting this: why the batch refused it.
fn refused_to_await(
    h: &mut H,
    ours: WorkNumber,
    item: ItemNumber,
    version: u64,
    awaits: Awaits,
) -> Vec<driver::batch::BatchRefused> {
    let call = asks_a_batch(h, ours);
    let acted = h.act_batch(ours, call, "Wait.", vec![awaiting(item, version, awaits)]);
    acted.refused.into_iter().map(|refusal| refusal.why).collect()
}

// A remark says a question awaits something only where something can come of it: another project that has an
// architect. Fails where one of these is taken.
#[test]
fn a_remark_awaiting_a_project_that_cannot_write_is_refused() {
    use driver::batch::{BatchRefused, OutOfReach};
    let (mut h, ours, item, work, ..) = one_question_asked();
    let version = version_of(&h, work, "scope");
    for (project, why) in [
        (PROJECT, OutOfReach::OwnProject),
        ("three", OutOfReach::NoArchitect("three".to_string())),
    ] {
        let refused = refused_to_await(&mut h, ours, item, version, Awaits::Project(project.to_string()));
        assert_eq!(refused, [BatchRefused::OutOfReach(why)], "{project}");
    }
    h.check();
}

// The same of an item: one that has ended and one the store does not have. Fails where one of these is taken.
#[test]
fn a_remark_awaiting_an_item_that_cannot_end_is_refused() {
    use driver::batch::{BatchRefused, OutOfReach};
    let (mut h, ours, item, work, other, other_work) = one_question_asked();
    h.changes_by(vec![(other, Asked::Cancel)], "Not needed.", &Actor::Owner);
    h.stops(other_work);
    let version = version_of(&h, work, "scope");
    let refused = refused_to_await(&mut h, ours, item, version, Awaits::Item(other.0));
    assert_eq!(refused, [BatchRefused::OutOfReach(OutOfReach::AwaitsEnded(other))]);
    let refused = refused_to_await(&mut h, ours, item, version, Awaits::Item(9999));
    let unknown = driver::Failed::NoSuchItem(ItemNumber(9999));
    assert_eq!(refused, [BatchRefused::Failed(unknown)]);
    h.check();
}

// No remark awaits anything of a version of the question that is not there, of one the same remark hands to the owner,
// or while the owner has not switched on that the architects answer. Fails where one of these is taken.
#[test]
fn a_remark_awaiting_with_nothing_to_answer_is_refused() {
    use driver::batch::{BatchRefused, OutOfReach};
    let (mut h, ours, item, work, ..) = one_question_asked();
    let version = version_of(&h, work, "scope");
    let gone = awaiting(item, version + 1, Awaits::Overseer);
    assert!(!one_batch(&mut h, ours, "Wait on a version that is not.", vec![gone]));
    let mut both = awaiting(item, version, Awaits::Overseer);
    if let BatchAct::Remark { reservation, .. } = &mut both {
        *reservation = Some(Reservation::ProjectRule);
    }
    let call = asks_a_batch(&mut h, ours);
    let acted = h.act_batch(ours, call, "Both.", vec![both]);
    let refused: Vec<_> = acted.refused.into_iter().map(|refusal| refusal.why).collect();
    assert_eq!(refused, [BatchRefused::OutOfReach(OutOfReach::AwaitsReserved)]);
    h.set_architect_answers(false);
    let refused = refused_to_await(&mut h, ours, item, version, Awaits::Overseer);
    assert_eq!(refused, [BatchRefused::OutOfReach(OutOfReach::AwaitsAnswersOff)]);
    h.check();
}

/// [`one_question_asked`], but for a question its cell does not wait for, on a flow whose merge waits for every
/// question to be answered: the question is asked and holds nothing until the check hands in.
fn one_question_ahead_of_the_merge() -> (H, WorkNumber, ItemNumber, WorkNumber, ItemNumber, WorkNumber) {
    let mut h = H::with_slots(vec![waiting_architect(), asking_with_merge_gate(true)], SLOTS);
    h.checking = false;
    let (top, ours) = h.add(waiting_root(PROJECT));
    h.let_on(ours);
    h.set_architect_answers(true);
    let (other, other_work) = h.add(under(top, "What is awaited", "asking"));
    let (item, work) = h.add(under(top, "A decision", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", false)];
    h.returns(work, came);
    (h, ours, item, work, other, other_work)
}

fn has_round(h: &H, of: WorkNumber) -> bool {
    (h.d().pending().iter()).any(|todo| todo.work == of && matches!(todo.effect, Effect::Round { .. }))
}

// The architect may mark a question before it holds its work, as it reads the new question. When the question then
// begins to hold the work and nothing has come from the awaited party, the wait is already dealt with: a round given it
// takes a return that names it and does nothing more. An early handoff to the owner applies the same way (decision
// question-handoffs-follow-the-question-version). Fails where that return is sent back.
#[test]
fn a_mark_made_before_the_question_holds_the_work_still_deals_with_its_wait() {
    let (mut h, ours, item, work, ..) = one_question_ahead_of_the_merge();
    h.tell(PROJECT, "two", "Our item waits for one of yours.");
    let early = awaiting(item, 1, Awaits::Overseer);
    assert!(one_batch(&mut h, ours, "I wait for what I asked for.", vec![early]));
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
    h.hands_in(work, &[("checked", None)]);
    assert_eq!(waits_on_owner(&h, work).len(), 1, "the question holds the merge");
    if has_round(&h, ours) {
        deals_with_everything(&mut h, ours);
        assert!(was_taken(&h, ours), "{:?}", h.round(ours));
    }
    h.check();
}

// What is awaited can come while the question holds nothing for a while, its work busy with something else. Once the
// work waits on the same question again, the architect must have been given the wait again: the mark says it still
// awaits what has already come, and nothing else would bring the wait back (decision a-wait-left-standing-is-sent-back:
// a marked wait is given back by the engine). The cause is kept over a restart and delivered when the question
// holds the work again. Each way what is awaited comes has a case, and the restart one. Fails
// where the wait stays set aside.
fn given_again_though_it_came_while_the_work_was_busy(awaited: &str) {
    let (mut h, ours, item, work, other, other_work) = one_question_ahead_of_the_merge();
    h.hands_in(work, &[("checked", None)]);
    let mut two = None;
    let awaits = match awaited {
        "overseer" | "restart" => Awaits::Overseer,
        "batch" => {
            let (_, architect) = h.add(waiting_root("two"));
            h.let_on(architect);
            h.tell("two", PROJECT, "When will you have it?");
            two = Some(architect);
            Awaits::Project("two".to_string())
        }
        _ => Awaits::Item(other.0),
    };
    marks_and_is_done(&mut h, ours, item, work, awaits);
    h.on(
        work,
        Event::Talked {
            who: work::talk::Who::Owner,
            to: work::talk::Who::Line("main".into()),
            text: "One more thing.".into(),
            after: 0,
        },
    );
    assert!(has_round(&h, work), "the work is busy with the owner's words");
    match awaited {
        "overseer" | "restart" => {
            let by = Actor::Session("overseer".to_string());
            let sayer = driver::entries::Sayer::Overseer { by: &by, after: 0 };
            h.told(PROJECT, sayer, "Here is the measurement.").expect("told");
        }
        "batch" => {
            let tell = BatchAct::Tell {
                to: Hearer::Architect(PROJECT.to_string()),
                words: "Here is the measurement.".to_string(),
            };
            let two = two.expect("the other architect");
            assert!(one_batch(&mut h, two, "Answer it.", vec![tell]));
        }
        "line" => {
            let written = Event::Talked {
                who: work::talk::Who::Line("main".into()),
                to: work::talk::Who::Architect,
                text: "Here is the measurement.".into(),
                after: 0,
            };
            h.on(other_work, written);
        }
        _ => {
            h.changes_by(vec![(other, Asked::Cancel)], "Measured already.", &Actor::Owner);
            h.stops(other_work);
        }
    }
    assert_eq!(entries(&h, ours, "owner_waits").len(), 1);
    if matches!(awaited, "restart" | "end") {
        h.reopen_with_the_works_going_on();
    }
    if has_round(&h, ours) {
        deals_with_everything(&mut h, ours);
    }
    h.sends(work, work::talk::Who::Owner, "Noted.");
    deals_with_everything(&mut h, work);
    let round = has_round(&h, work).then(|| h.round(work));
    assert_eq!(
        waits_on_owner(&h, work).len(),
        1,
        "the question holds the merge again: {:?} {round:?}",
        h.decision(work)
    );
    let notices = entries(&h, ours, "owner_waits");
    assert_eq!(notices.len(), 2);
    if awaited == "end" {
        assert!(
            notices[1].contains(&format!("{other} \"What is awaited\" ended.")),
            "{notices:?}"
        );
    }
    // A second architect or a restart leaves no time to check the store as well, which the other cases do.
    if matches!(awaited, "overseer" | "end" | "line") {
        h.check();
    }
}

#[test]
fn a_wait_is_given_again_though_the_overseer_wrote_while_its_work_was_busy() {
    given_again_though_it_came_while_the_work_was_busy("overseer");
}

#[test]
fn a_wait_is_given_again_though_the_awaited_item_ended_while_its_work_was_busy() {
    given_again_though_it_came_while_the_work_was_busy("end");
}

#[test]
fn a_wait_is_given_again_though_the_awaited_architect_told_while_its_work_was_busy() {
    given_again_though_it_came_while_the_work_was_busy("batch");
}

#[test]
fn a_wait_is_given_again_though_a_line_of_the_awaited_item_wrote_while_its_work_was_busy() {
    given_again_though_it_came_while_the_work_was_busy("line");
}

#[test]
fn a_wait_is_given_again_though_the_driver_restarted_after_the_overseer_wrote() {
    given_again_though_it_came_while_the_work_was_busy("restart");
}

#[test]
fn an_earlier_reply_cannot_wake_a_new_mark_after_restart() {
    let (mut h, ours, item, work, ..) = one_question_ahead_of_the_merge();
    h.tell(PROJECT, "two", "Our item waits for one of yours.");
    let mark = awaiting(item, 1, Awaits::Overseer);
    assert!(one_batch(&mut h, ours, "Await the measurement.", vec![mark.clone()]));
    deals_with_everything(&mut h, ours);
    assert!(has_round(&h, work));
    let by = Actor::Session("overseer".to_string());
    let sayer = driver::entries::Sayer::Overseer { by: &by, after: 0 };
    h.told(PROJECT, sayer, "An earlier reply.").unwrap();
    assert!(one_batch(&mut h, ours, "Await the next measurement.", vec![mark]));
    deals_with_everything(&mut h, ours);
    h.reopen_with_the_works_going_on();
    h.hands_in(work, &[("checked", None)]);
    assert_eq!(waits_on_owner(&h, work).len(), 1);
    assert!(entries(&h, ours, "owner_waits").is_empty());

    let sayer = driver::entries::Sayer::Overseer { by: &by, after: 0 };
    h.told(PROJECT, sayer, "The requested measurement.").unwrap();
    let notices = entries(&h, ours, "owner_waits");
    assert_eq!(notices.len(), 1);
    assert!(
        notices[0].contains("This wait is due again. The overseer wrote to you."),
        "{notices:?}"
    );
}

// What is awaited is kept with the remark, so that a driver opened anew still gives the wait again when it comes. Fails
// where the new driver does not know what the wait awaits.
#[test]
fn a_wait_is_given_again_to_a_driver_opened_anew() {
    let (mut h, ours, item, work, ..) = one_question_asked();
    marks_and_is_done(&mut h, ours, item, work, Awaits::Overseer);
    h.reopen();
    let by = Actor::Session("overseer".to_string());
    let sayer = driver::entries::Sayer::Overseer { by: &by, after: 0 };
    h.told(PROJECT, sayer, "Here is the measurement.").expect("told");
    assert_eq!(entries(&h, ours, "owner_waits").len(), 2);
    h.check();
}

// The awaited party writes while the owner has the switch off, when the architect is given no wait. Switching it on
// gives the wait again. Fails where the wait is not given again.
#[test]
fn a_marked_wait_is_given_again_as_the_switch_goes_back_on() {
    let (mut h, ours, item, work, ..) = one_question_asked();
    marks_and_is_done(&mut h, ours, item, work, Awaits::Overseer);
    h.set_architect_answers(false);
    let by = Actor::Session("overseer".to_string());
    let sayer = driver::entries::Sayer::Overseer { by: &by, after: 0 };
    h.told(PROJECT, sayer, "Here is the measurement.").expect("told");
    assert_eq!(entries(&h, ours, "owner_waits").len(), 1);
    h.set_architect_answers(true);
    assert_eq!(entries(&h, ours, "owner_waits").len(), 2);
    h.check();
}

// A wait that awaits an item is given again for that item alone: neither the overseer's words nor those of a line of
// another item bring it back. Fails where either does.
#[test]
fn a_wait_awaiting_an_item_is_not_given_again_by_others() {
    let (mut h, ours, item, work, other, _) = one_question_asked();
    marks_and_is_done(&mut h, ours, item, work, Awaits::Item(other.0));
    let by = Actor::Session("overseer".to_string());
    let sayer = driver::entries::Sayer::Overseer { by: &by, after: 0 };
    h.told(PROJECT, sayer, "Something else.").expect("told");
    let written = Event::Talked {
        who: work::talk::Who::Line("main".into()),
        to: work::talk::Who::Architect,
        text: "About my own item.".into(),
        after: 0,
    };
    h.on(work, written);
    assert_eq!(entries(&h, ours, "owner_waits").len(), 1);
    h.check();
}

// A second mark on a question that holds nothing deals with its wait as the first does: the awaited party wrote, the
// architect has read it and says it still waits, and then the question begins to hold the work. Nothing has come since
// that mark, so a round given the wait takes a return that names it and does nothing more. Fails where that return is
// sent back.
#[test]
fn a_second_mark_made_before_the_question_holds_the_work_still_deals_with_its_wait() {
    let (mut h, ours, item, work, ..) = one_question_ahead_of_the_merge();
    h.tell(PROJECT, "two", "Our item waits for one of yours.");
    let early = awaiting(item, 1, Awaits::Overseer);
    assert!(one_batch(&mut h, ours, "I wait for what I asked for.", vec![early]));
    deals_with_everything(&mut h, ours);
    let by = Actor::Session("overseer".to_string());
    let sayer = driver::entries::Sayer::Overseer { by: &by, after: 0 };
    h.told(PROJECT, sayer, "Not yet: tomorrow.").expect("told");
    let again = awaiting(item, 1, Awaits::Overseer);
    assert!(one_batch(&mut h, ours, "I still wait for it.", vec![again]));
    deals_with_everything(&mut h, ours);
    assert!(was_taken(&h, ours));
    h.hands_in(work, &[("checked", None)]);
    assert_eq!(waits_on_owner(&h, work).len(), 1, "the question holds the merge");
    if has_round(&h, ours) {
        deals_with_everything(&mut h, ours);
        assert!(was_taken(&h, ours), "{:?}", h.round(ours));
    }
    h.check();
}

// A question a cell asked and the owner answered, both written by the engine itself, is read from the store's view
// `answered_questions` with what was asked and what was answered. Fails where the engine writes either text at another
// place than the view reads it from.
#[test]
fn a_question_asked_and_answered_through_the_engine_is_read_as_answered() {
    let mut h = harness(SLOTS);
    let (top, ..) = architect(&mut h);
    let (_, work) = h.add(under(top, "A decision for the owner", "asking"));
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![question("scope", true)];
    h.returns(work, came);
    let version = version_of(&h, work, "scope");
    h.on(
        work,
        Event::Answer {
            question: "scope".to_string(),
            version,
            option: 2,
            why: None,
        },
    );
    let db = rusqlite::Connection::open(&h.db.path).expect("the database opens");
    let (question, asked, answered, again): (String, String, String, bool) = db
        .query_row(
            "SELECT question, asked, answered, asked_again FROM answered_questions",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .expect("the one answered question");
    assert_eq!((question.as_str(), again), ("scope", false));
    assert!(asked.contains("Which way for scope?"), "{asked}");
    assert!(
        answered.contains("answered:") && answered.contains("the other way"),
        "{answered}"
    );
}
