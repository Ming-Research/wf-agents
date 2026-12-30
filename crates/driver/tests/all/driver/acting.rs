//! The batch of the tool `act`, by which a project's architect, the work of the project's root, keeps the project's
//! items (module `batch`): its acts work on copies and are made all of them or none, every refusal said at once; a
//! batch made is kept with the call's result in one scope of the store, each act with the architect of the project, the
//! run and the call; an add names its item for the later acts by its place among the batch's adds; and an act reaches
//! only the project's own items, on the root only a talk and the items the root depends on. Beside the items, a batch
//! tells another project's architect, adds and changes observations, kept in its write, and closes pull requests, its
//! call then waiting for the host.

use std::collections::BTreeMap;

use decide::{BlockId, CellId};
use driver::batch::{
    Adding, BatchAct, BatchRefused, Batched, Changing, Hearer, Named, Observing, OutOfReach, Refusal, Twice,
};
use driver::entries::ARCHITECTS;
use driver::{Asked, NewItem};
use engine::{Ask, Question, Refused, Way};
use flow::{Compiled, Source, compile};
use store::{BatchOutcome, ItemChange, NewObservation, ObservationChange, Observations, PullClose, Selection, Storage};
use work::{Acted, Actor, Work};

use super::entries::entries;

use super::*;

/// The flow of a project's root: one agent's cell, which keeps the items and asks for calls, on a flow whose items
/// stand at a root and that has no cell that ends its work, which runs while the root is open in the running scope.
pub(super) fn keeper() -> Compiled {
    keeper_with_slot(true)
}

fn keeper_with_slot(slot: bool) -> Compiled {
    let flow = r#"
        name = "keeper"
        root = true
        order = ["keep"]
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
        RUNNING_BLOCK,
    ];
    let keep = r#"
        title = "Keep"
        kind = "agent"
        line = "main"
        task = "Keep the project's items."
        watches = ["start"]
        reads = ["notes"]
        outputs = ["notes"]

        [kinds]
        start = "last_and_latest"
        notes = "latest"
    "#;
    let keep = keep.replace("[kinds]", &format!("takes_slot = {slot}\n[kinds]"));
    compiled(flow, &parts, &[("keep", &keep)])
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

/// A flow of one agent's cell that plans the work and asks the owner questions of its own, one of which, `split`, its
/// file names as the question in which it asks how its work is to be split.
fn splitting() -> Compiled {
    splitting_with(&[])
}

fn splitting_with(extra: &[(&str, &str)]) -> Compiled {
    let flow = r#"
        name = "splitting"
        order = ["plan"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/text.toml", ""),
        ("blocks/plan_questions.toml", QUESTIONS),
        OWNER_MESSAGES,
        START_BLOCK,
    ];
    let plan = r#"
        title = "Plan"
        kind = "agent"
        line = "main"
        task = "Plan the work, and ask how it is to be split."
        split_question = "split"
        watches = ["start", "plan_questions", "main_owner_messages"]
        reads = ["text"]
        outputs = ["text", "plan_questions"]

        [kinds]
        start = "last_and_latest"
        plan_questions = "all"
        main_owner_messages = { new_entries = 3 }
        text = "latest"
    "#;
    let parts: Vec<_> = parts.into_iter().chain(extra.iter().copied()).collect();
    compiled(flow, &parts, &[("plan", plan)])
}

/// The tests' harness with the flows of a root and of a work that asks how it is split, beside the others.
fn harness() -> H {
    H::with(vec![plain(), deliver(), keeper(), splitting()])
}

/// The project's root, let on: its keeper's round is under way.
pub(super) fn root(h: &mut H) -> (ItemNumber, WorkNumber) {
    let (item, work) = h.add(NewItem {
        root: true,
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
pub(super) fn asks_many(h: &mut H, root: WorkNumber, many: usize) -> Vec<HaltId> {
    let ask = Ask::Tool {
        name: driver::batch::ACT.to_string(),
        input: "{\"why\": \"the test's\", \"acts\": []}".to_string(),
    };
    h.returns(root, Came::asks(vec![ask; many]));
    let halted = &h.d().work(root).expect("the root").work.records.halted;
    halted[halted.len() - many..].iter().map(|halted| halted.halt).collect()
}

/// An item of the project, standing under the item `under`, added by the owner: it runs where `under` runs.
fn under(h: &mut H, title: &str, under: ItemNumber) -> (ItemNumber, WorkNumber) {
    h.add(NewItem {
        under: vec![under],
        ..new_item(title, &[], "plain")
    })
}

#[test]
fn an_act_batch_leaves_a_reissued_read_waiting_for_its_answer() {
    let mut db = Db::new();
    db.results_not_kept.insert("look".into());
    let mut h = H::with_db(db, vec![keeper(), plain()], slots_of(SLOTS), None);
    let (root, keeper) = root(&mut h);
    let (_, work) = under(&mut h, "Read the project", root);
    let pause = || engine_pause("A round of it failed.");
    let calls = h.returns(work, Came::asks(vec![tool("look")]));
    let [
        Todo {
            effect: Effect::Halt { halt, .. },
            ..
        },
    ] = calls.as_slice()
    else {
        panic!("expected one look call: {calls:?}");
    };
    h.on(work, pause());
    assert!(h.answer(work, *halt).is_empty());
    let act = asks(&mut h, keeper);

    h.reopen();
    assert_eq!(h.let_on(work), calls);
    assert!(h.on(work, pause()).is_empty());

    let batch = h.act_batch(keeper, act, "No item needs a change.", vec![]);
    assert!(batch.made(), "{batch:?}");
    assert_eq!(h.outstanding, calls);
    assert!(h.answer(work, *halt).is_empty());
    h.let_on(work);
    assert_eq!(h.round(work).3, Given::Results(vec![*halt]));
}

#[test]
fn a_batch_admits_slotless_rounds_using_the_committed_account_wait() {
    let flow = compiled(
        "name = 'slotless'\norder = ['write']\n[limits]\nruns = 2\nreturns = 2\ncalls = 3\nleaves = 3",
        &[("lines/main.toml", ""), START_BLOCK, RUNNING_BLOCK],
        &[(
            "write",
            r#"
            title = "Write"
            kind = "agent"
            line = "main"
            task = "Write."
            takes_slot = false
            watches = ["start"]
            kinds = { start = "latest" }
        "#,
        )],
    );
    let mut h = H::with(vec![plain(), deliver(), keeper(), flow]);
    h.add_account("limited");
    h.add_account("ready");
    h.take_account("ready");
    let (root, keeper) = root(&mut h);
    // The item that meets the limit stands under an item on hold until it is pinned, so that its round begins pinned:
    // the limit is then the pinned account's alone, and holds no round of an item pinned to none. The pins are the
    // owner's: no act of a batch names an account.
    let (pinning, _) = under(&mut h, "Pin first", root);
    h.change(
        pinning,
        ItemChange::Hold(Some("The account is not pinned yet.".to_string())),
    );
    let (source, source_work) = h.add(NewItem {
        under: vec![pinning],
        ..new_item("Meet the limit", &[], "plain")
    });
    h.change(
        source,
        ItemChange::Account(Some(store::Pin {
            account: "limited".into(),
            program: String::new(),
        })),
    );
    h.change(pinning, ItemChange::Hold(None));
    h.ran_under(source_work, "limited");
    let resets = Time(h.clock + 3_600_000);
    super::outage::fails(&mut h, source_work, decide::run::Failure::UsageLimit, Some(resets));
    assert!(h.d().pinned_waits()["limited"].holds());

    // The comparisons stand under an item on hold, which they inherit, so that nothing of them begins before the batch.
    let (compare, _) = under(&mut h, "Compare", root);
    h.change(compare, ItemChange::Hold(Some("The accounts are not set.".to_string())));
    let add_comparison = |h: &mut H, title| {
        h.add(NewItem {
            under: vec![compare],
            ..new_item(title, &[], "slotless")
        })
        .0
    };
    let limited = add_comparison(&mut h, "Limited comparison");
    let ready = add_comparison(&mut h, "Ready comparison");
    for (number, account) in [(limited, "limited"), (ready, "ready")] {
        let pin = ItemChange::Account(Some(store::Pin {
            account: account.into(),
            program: String::new(),
        }));
        h.change(number, pin);
    }
    h.set_architect_answers(true);
    let calls = asks_many(&mut h, keeper, 1);
    let mut acts = vec![BatchAct::Change {
        item: Named::Item(compare),
        change: Changing::Hold(None),
    }];
    for number in [limited, ready] {
        acts.push(BatchAct::Change {
            item: Named::Item(number),
            change: Changing::HoldsBeforeMerge(true),
        });
    }
    let batched = h.act_batch(
        keeper,
        calls[0],
        "Let the comparisons begin and hold them before their merge.",
        acts,
    );
    assert!(batched.made(), "{batched:?}");
    let admitted = |h: &H, item| h.d().work(work_of(h, item)).unwrap().work.records.rounds.len();
    // How the work stands, said where a round it should have begun did not: its item's standing, what the walk decides,
    // the blocks written to it and how many runs it started.
    let stands = |h: &H, item| {
        let kept = h.d().work(work_of(h, item)).unwrap();
        let records = &kept.work.records;
        let written: Vec<_> = (records.written.iter())
            .map(|w| (w.block.clone(), w.value.clone()))
            .collect();
        let decided = decide::decide(&kept.flow.flow, records);
        let started = records.started.len();
        format!(
            "{:?}; {decided:?}; {written:?}; started {started}",
            h.d().standing_of(item)
        )
    };
    assert_eq!(admitted(&h, limited), 0, "the pinned account is at its limit");
    assert_eq!(
        admitted(&h, ready),
        1,
        "the slotless cell starts on the ready account: {}",
        stands(&h, ready)
    );
    assert!(item(&h, ready).holds_before_merge);

    // The owner takes the item off its account: it goes on at once under the account in use.
    assert!(h.change(limited, ItemChange::Account(None)).0);
    assert!(item(&h, limited).account.is_none());
    assert_eq!(admitted(&h, limited), 1, "unpinning selects the ready account");
}

#[test]
fn a_merge_hold_needs_an_item_in_scope_and_the_live_switch() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, _) = under(&mut h, "Keep its title", root);
    let (other, _) = of_another_project(&mut h, "Other project's work");
    let calls = asks_many(&mut h, keeper, 3);
    let hold = |item| BatchAct::Change {
        item: Named::Item(item),
        change: Changing::HoldsBeforeMerge(true),
    };
    let batched = h.act_batch(keeper, calls[0], "Hold it.", vec![hold(own)]);
    assert_eq!(refusals(&batched), [out(0, OutOfReach::ControlsOff(own))]);
    h.set_architect_answers(true);
    let batched = h.act_batch(keeper, calls[1], "Hold it.", vec![hold(root)]);
    assert_eq!(refusals(&batched), [out(0, OutOfReach::OnRoot(root))]);
    let batched = h.act_batch(keeper, calls[2], "Hold it.", vec![hold(other)]);
    assert_eq!(refusals(&batched), [out(0, OutOfReach::OtherProject(other))]);
    for number in [root, own, other] {
        assert!(!item(&h, number).holds_before_merge);
    }
}

// The owner pins a work a safety refusal paused to an account of the other program from the command line, which no act
// of the architect's batch does, and lets it on: the pin is kept, the work goes on, and its line has the one session the
// refusal began and no other. Fails where the refusal keeps the pin or the let-on from the owner, or begins no session.
#[test]
fn the_owner_pins_a_work_a_safety_refusal_paused_to_an_account_of_the_other_program_and_lets_it_on() {
    let mut h = harness();
    h.add_account_for("other", "codex");
    let (root, _) = root(&mut h);
    let (own, refused) = under(&mut h, "Refused by the service", root);
    h.let_on(refused);
    super::outage::fails(&mut h, refused, decide::run::Failure::Flagged, None);
    let rounds = h.d().work(refused).unwrap().work.records.rounds.len();
    let pin = ItemChange::Account(Some(store::Pin {
        account: "other".into(),
        program: String::new(),
    }));
    assert!(h.change(own, pin).0, "the pin is taken");
    assert_eq!(
        self::item(&h, own).account.as_ref().map(|pin| pin.program.as_str()),
        Some("codex")
    );
    h.let_on(refused);
    let kept = h.d().work(refused).unwrap();
    assert!(!decide::paused(&kept.work.records), "the owner let it on");
    assert!(kept.work.records.rounds.len() > rounds, "its next round was given");
    let whys: Vec<_> = kept.work.sessions.iter().map(|session| session.why.clone()).collect();
    assert_eq!(
        whys,
        [work::Why::Flagged],
        "the refusal began one session, and no other follows"
    );
}

/// The round of the work under way fails as a round the provider's safety check refused: the kind the agents' program
/// told, or, as an earlier release kept it, an unclassified error that carries the words of Codex's refusal.
fn refused_for_safety(h: &mut H, work: WorkNumber, as_kind: bool) {
    let (run, ..) = h.round(work);
    let spent = h.spent();
    let (failure, why) = match as_kind {
        true => (decide::run::Failure::Flagged, "flagged".to_string()),
        false => (
            decide::run::Failure::Other,
            format!("codex exited with code 1: {}", decide::run::CODEX_SAFETY_REFUSAL),
        ),
    };
    h.on(
        work,
        Event::Failed {
            run,
            why,
            failure,
            resets: None,
            hindrance: None,
            spent,
            stopped_after_ms: None,
        },
    );
}

/// A batch of the architect's `resume` of this item, made by this call, with answering on or not as the harness is.
fn resumes(h: &mut H, keeper: WorkNumber, call: HaltId, item: ItemNumber) -> Batched {
    h.act_batch(
        keeper,
        call,
        "Let it go on.",
        vec![BatchAct::Resume {
            item: Named::Item(item),
        }],
    )
}

// A work the provider's safety check refused a round of is let on by the owner or the overseer alone: the architect's
// `resume` is refused with answering on, whether the failure was told as a safety refusal or kept by an earlier release
// as an unclassified error with Codex's words, and the work stays paused; the owner's letting on goes on as before.
// Fails where the architect lets such a work on, or the owner cannot.
#[test]
fn the_architect_cannot_resume_a_work_a_safety_refusal_paused_and_the_owner_can() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let mut refused = Vec::new();
    for as_kind in [true, false] {
        let (own, work) = under(&mut h, "Refused by the service", root);
        h.let_on(work);
        refused_for_safety(&mut h, work, as_kind);
        assert!(decide::paused(&h.d().work(work).unwrap().work.records));
        refused.push((own, work));
    }
    h.set_architect_answers(true);
    let calls = asks_many(&mut h, keeper, refused.len());
    for ((own, work), call) in refused.into_iter().zip(calls) {
        let rounds = h.d().work(work).unwrap().work.records.rounds.len();
        let batched = resumes(&mut h, keeper, call, own);
        assert_eq!(refusals(&batched), [out(0, OutOfReach::SafetyHold(own))]);
        let kept = h.d().work(work).unwrap();
        assert!(decide::paused(&kept.work.records), "the architect's resume was refused");
        assert_eq!(kept.work.records.rounds.len(), rounds);
        h.let_on(work);
        assert!(
            !decide::paused(&h.d().work(work).unwrap().work.records),
            "the owner let it on"
        );
    }
}

// Any other pause is the architect's to let on while answering is on, as before: a round that failed for another kind
// of cause, and one that failed with words no safety check says. Fails where the refusal reaches a pause that no safety
// check made.
#[test]
fn the_architect_still_resumes_a_work_that_another_failure_paused() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let mut paused = Vec::new();
    for failure in [decide::run::Failure::Other, decide::run::Failure::PromptTooLong] {
        let (own, work) = under(&mut h, "Failed in its own way", root);
        h.let_on(work);
        super::outage::fails(&mut h, work, failure, None);
        assert!(decide::paused(&h.d().work(work).unwrap().work.records));
        paused.push((own, work));
    }
    h.set_architect_answers(true);
    let calls = asks_many(&mut h, keeper, paused.len());
    for ((own, work), call) in paused.into_iter().zip(calls) {
        let batched = resumes(&mut h, keeper, call, own);
        assert!(batched.made(), "{batched:?}");
        assert!(!decide::paused(&h.d().work(work).unwrap().work.records));
    }
}

// What a safety refusal paused is judged from the rounds since the owner last let the work on: once the owner lets it
// on, a later pause of the engine, whether a round failed for another cause or the engine paused with no failed round,
// is the architect's to let on again. Fails where the refusal before the letting on still holds the work's later pause.
#[test]
fn a_pause_after_the_owner_let_a_safety_pause_on_is_the_architects_again() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    h.set_architect_answers(true);
    let mut paused = Vec::new();
    for failed_round in [true, false] {
        let (own, work) = under(&mut h, "Refused, then paused again", root);
        h.let_on(work);
        refused_for_safety(&mut h, work, true);
        h.let_on(work);
        if failed_round {
            super::outage::fails(&mut h, work, decide::run::Failure::Other, None);
        } else {
            h.on(
                work,
                Event::Paused {
                    by: Pauser::Engine,
                    why: Some("The engine paused it.".to_string()),
                    waits_for: Vec::new(),
                    batch: None,
                },
            );
        }
        assert!(decide::paused(&h.d().work(work).unwrap().work.records));
        paused.push((own, work));
    }
    let calls = asks_many(&mut h, keeper, paused.len());
    for ((own, _), call) in paused.into_iter().zip(calls) {
        let batched = resumes(&mut h, keeper, call, own);
        assert!(batched.made(), "{batched:?}");
    }
}

// The wait of a safety pause is the owner's alone: no act of the architect ends it, and the page names no architect to
// follow it up; the wait of another pause names the project's architect while answering is on. Fails where the two are
// read alike.
#[test]
fn the_wait_of_a_safety_pause_is_the_owners_alone() {
    use driver::owner::Ends;
    let mut h = harness();
    let (root, _) = root(&mut h);
    let (_, refused) = under(&mut h, "Refused by the service", root);
    let (_, failed) = under(&mut h, "Failed in its own way", root);
    h.let_on(refused);
    h.let_on(failed);
    refused_for_safety(&mut h, refused, true);
    super::outage::fails(&mut h, failed, decide::run::Failure::Other, None);
    h.set_architect_answers(true);
    let driver = h.d();
    assert_eq!(
        driver.architect_for_wait(driver.work(refused).unwrap(), &Ends::Resume),
        None
    );
    assert_eq!(
        driver.architect_for_wait(driver.work(failed).unwrap(), &Ends::Resume),
        Some(PROJECT)
    );
}

// Cancelling a work a safety refusal paused is as cancelling any other: the project's architect cancels its item in a
// batch, where the refusal once left the cancelling to the owner and the overseer alone. Fails where the refusal keeps
// the architect from cancelling the item.
#[test]
fn a_work_a_safety_refusal_paused_is_cancelled_as_any_other_work() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, refused) = under(&mut h, "Refused by the service", root);
    h.let_on(refused);
    super::outage::fails(&mut h, refused, decide::run::Failure::Flagged, None);
    h.set_architect_answers(true);
    let calls = asks_many(&mut h, keeper, 1);
    let batched = h.act_batch(
        keeper,
        calls[0],
        "It cannot be done.",
        vec![BatchAct::Change {
            item: Named::Item(own),
            change: Changing::Cancel,
        }],
    );
    assert!(batched.made(), "{batched:?}");
    assert!(h.d().work(refused).unwrap().work.records.cancelled().is_some());
}

#[test]
fn an_architect_can_clear_its_merge_hold_until_the_first_check_round_starts() {
    let mut h = H::with(vec![keeper(), super::lots::lots_flow()]);
    super::lots::declare(&mut h, 1);
    let (root, architect) = root(&mut h);
    let add = |h: &mut H, title| {
        h.add(NewItem {
            under: vec![root],
            ..new_item(title, &[], "lots")
        })
    };
    // The lot holds one work, and the first in the root's order comes to check first: the others wait for the turn.
    let (checking, checking_work) = add(&mut h, "Keep the check's hold");
    let (queued, queued_work) = add(&mut h, "Clear the queued hold");
    let (owner, _) = add(&mut h, "Keep the owner's hold");
    h.change(owner, ItemChange::HoldsBeforeMerge(true));
    h.set_architect_answers(true);
    let calls = asks_many(&mut h, architect, 4);
    let hold = |item, holds| BatchAct::Change {
        item: Named::Item(item),
        change: Changing::HoldsBeforeMerge(holds),
    };
    assert!(
        h.act_batch(
            architect,
            calls[0],
            "Read both proposals.",
            vec![hold(queued, true), hold(checking, true)]
        )
        .made()
    );
    assert!(
        h.act_batch(
            architect,
            calls[1],
            "The queued proposal was read.",
            vec![hold(queued, false)]
        )
        .made()
    );
    assert!(!item(&h, queued).holds_before_merge);
    assert!(h.d().work(queued_work).unwrap().work.records.rounds.is_empty());
    h.outside("main", "Main is at 1.");
    assert_eq!(h.round(checking_work).1, "check");
    let batched = h.act_batch(
        architect,
        calls[2],
        "The check already started.",
        vec![
            BatchAct::Change {
                item: Named::Item(checking),
                change: Changing::Title("Changed".into()),
            },
            hold(checking, false),
        ],
    );
    assert_eq!(refusals(&batched), [out(1, OutOfReach::MergeCheckStarted(checking))]);
    assert_eq!(item(&h, checking).title, "Keep the check's hold");
    assert!(item(&h, checking).holds_before_merge);
    let batched = h.act_batch(
        architect,
        calls[3],
        "Only the owner can clear it.",
        vec![hold(owner, false)],
    );
    assert_eq!(refusals(&batched), [out(0, OutOfReach::HoldSetBySomeoneElse(owner))]);
    assert!(item(&h, owner).holds_before_merge);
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
// the item by it: here a deliver item under the root and a work under the deliver item, in one batch. The result says
// the number each add got, which is the number the store gave; the call's result is kept with the work that asked, and
// each change the batch made and each item it added are kept as the architect's, with the run and the call. The works
// added run, their items under the root, which runs, and none of them is paused.
#[test]
fn a_batch_adds_items_named_by_their_place_and_says_the_number_each_got() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let call = asks(&mut h, keeper);
    let first = next_item(&h);
    let acts = vec![
        adding("Deliver the greeting", "deliver", vec![Named::Item(root)]),
        adding("Greet the user", "plain", vec![Named::Added(0)]),
    ];
    let batched = h.act_batch(keeper, call, "The greeting is the next thing to deliver.", acts);
    assert!(batched.made(), "{batched:?}");
    let (deliver, greet) = (first, ItemNumber(first.0 + 1));
    assert_eq!(batched.added, [deliver, greet]);
    assert!(item(&h, root).depends_on.contains(&deliver));
    assert_eq!(item(&h, deliver).depends_on, [greet]);
    assert_eq!(item(&h, greet).project.as_deref(), Some(PROJECT));
    for added in [deliver, greet] {
        let kept = h.d().work(work_of(&h, added)).expect("the work added");
        assert!(!decide::paused(&kept.work.records), "a work added is not paused");
        assert_eq!(h.d().standing_of(added), Some(store::standing::ItemStanding::Running));
    }
    assert_eq!(h.dependencies(work_of(&h, deliver)).as_deref(), Some("waiting"));
    assert_eq!(h.round(work_of(&h, greet)).1, "write");
    let architect = Actor::Architect {
        project: PROJECT.to_string(),
        work: keeper.0,
        run: run_of(&h, keeper, call),
        call,
    };
    let root_item = item(&h, root);
    let added_under = (root_item.changes().iter())
        .find(|change| change.what == ItemChange::DependsOn(deliver))
        .expect("the root came to depend on the deliver item");
    assert_eq!(added_under.by.as_ref(), Some(&architect));
    // Who added each item is kept with its work's first moment, the add's, which the page reads it from.
    for added in [deliver, greet] {
        let kept = h.d().work(work_of(&h, added)).expect("the work added").work;
        let first = kept.moments.first().expect("the add's moment").from;
        assert_eq!(
            kept.acted_for(first).map(|acted| &acted.by),
            Some(&architect),
            "{added}"
        );
    }
    let kept = h.d().work(keeper).expect("the root").work;
    assert_eq!(
        kept.results
            .get(&call)
            .map(|r| r.read().expect("the text is held").to_string()),
        Some(format!("{batched:?}"))
    );
}

/// The runs of the work that started and are neither finished nor abandoned.
fn open_runs(h: &H, work: WorkNumber) -> Vec<RunId> {
    let records = &h.d().work(work).expect("the work").work.records;
    (records.started.iter())
        .filter(|started| records.run_open(started.run))
        .map(|started| started.run)
        .collect()
}

// A deliver item added in a batch begins nothing before the batch is kept, though it is made of nothing as it is added
// and its item runs: an item added under it later in the batch is taken, and the deliver item waits for it, no run of
// its cell open. Fails where the deliver item's act begins as it is added, which delivers it made of nothing and
// refuses the add under it as merging (`Unchangeable::Merging`).
#[test]
fn a_deliver_item_added_in_a_batch_begins_nothing_before_the_batch_is_kept_and_waits_for_the_item_added_under_it() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let call = asks(&mut h, keeper);
    let first = next_item(&h);
    let acts = vec![
        adding("Deliver the greeting", "deliver", vec![Named::Item(root)]),
        adding("Greet the user", "plain", vec![Named::Added(0)]),
    ];
    let batched = h.act_batch(keeper, call, "The greeting comes next.", acts);
    assert!(batched.made(), "{batched:?}");
    let delivering = work_of(&h, first);
    assert_eq!(h.dependencies(delivering).as_deref(), Some("waiting"));
    assert_eq!(open_runs(&h, delivering), vec![]);
}

// A cancel then a reopen of the same item in one batch is refused at the reopen, for the cancel is letting go of what
// the work held: what the batch's model of the items says of that is kept where the runs of the copies are read. Fails
// where the reopen is taken.
#[test]
fn a_cancel_then_a_reopen_of_an_item_in_one_batch_is_refused_at_the_reopen() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, _) = under(&mut h, "Greet the user", root);
    let call = asks(&mut h, keeper);
    let acts = vec![
        BatchAct::Change {
            item: Named::Item(own),
            change: Changing::Cancel,
        },
        BatchAct::Change {
            item: Named::Item(own),
            change: Changing::Reopen,
        },
    ];
    let batched = h.act_batch(keeper, call, "Think again.", acts);
    assert_eq!(
        refusals(&batched).iter().map(|(at, _)| *at).collect::<Vec<_>>(),
        [Some(1)]
    );
}

// A batch made keeps, under the call that asked for it, that it was made and the number each of its adds gave its item,
// in the order of the adds, so that an add is named by its item later, one given no `as` among them; after a stop they
// read the same. The tests of a batch the store refuses as it is kept, and of a stop in its write, hold that the one
// keeps that it was refused and no number, and the other nothing. Fails where an add's number is lost, kept out of order
// or lost at a stop, or where the batch is not kept as made.
#[test]
fn a_batch_made_keeps_the_number_each_add_gave_its_item_under_its_call() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let call = asks(&mut h, keeper);
    let first = next_item(&h);
    let acts = vec![
        adding("Deliver the greeting", "deliver", vec![Named::Item(root)]),
        adding("Greet the user", "plain", vec![Named::Added(0)]),
    ];
    let batched = h.act_batch(keeper, call, "The greeting comes next.", acts);
    assert!(batched.made(), "{batched:?}");
    let added = vec![first, ItemNumber(first.0 + 1)];
    assert_eq!(batched.added, added);
    let outcome = BTreeMap::from([(
        call,
        BatchOutcome {
            made: true,
            adds: added,
        },
    )]);
    assert_eq!(h.d().batch_outcomes(keeper, &[call]).expect("the store reads"), outcome);
    h.restart();
    assert_eq!(h.d().batch_outcomes(keeper, &[call]).expect("the store reads"), outcome);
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
    let others_before: Vec<Work> = crate::support::every(h.d())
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
        BatchAct::Change {
            item: Named::Item(other),
            change: Changing::Hold(Some("Wait.".to_string())),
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
    let others_after: Vec<Work> = crate::support::every(h.d())
        .filter(|kept| kept.head.number != keeper)
        .map(|kept| kept.work.clone())
        .collect();
    assert_eq!(others_after, others_before);
    let kept = h.d().work(keeper).expect("the root").work;
    assert_eq!(
        kept.results
            .get(&call)
            .map(|r| r.read().expect("the text is held").to_string()),
        Some(format!("{batched:?}"))
    );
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
    assert_eq!(
        kept.results
            .get(&call)
            .map(|r| r.read().expect("the text is held").to_string()),
        Some(format!("{batched:?}"))
    );
    let refused = h.refused(|driver, now| {
        driver
            .act_batch(now, (keeper, call), "again", acts, &Default::default(), |_| {
                String::new()
            })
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
            to: work::talk::Who::Owner,
            wait: None,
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

// A question about direction is said by the architect through its batch, on a work that is already going. A batch
// that tries to ask another project's owner in its talk is refused in full. Neither talking nor recording a choice
// asks the walk to pause or let the work on.
#[test]
fn a_direction_question_belongs_to_the_architects_project_and_can_be_asked_as_the_work_goes_on() {
    let mut h = harness();
    let (home, keeping) = root(&mut h);
    let (item, work) = under(&mut h, "Study the first case", home);
    let (other, other_work) = of_another_project(&mut h, "Say goodbye");
    h.let_on(work);
    let before = h.d().work(work).unwrap().work.records.clone();
    assert!(!decide::paused(&before));
    let ask = |item| BatchAct::AskItem {
        item: Named::Item(item),
        question: work::talk::ItemQuestion {
            version: 1,
            ask: "Which case should the follow-up study?".to_string(),
            options: vec![
                Way {
                    does: "Study the first case".to_string(),
                    follows: "The follow-up covers one case.".to_string(),
                }
                .into(),
                Way {
                    does: "Compare both cases".to_string(),
                    follows: "The follow-up records both results.".to_string(),
                }
                .into(),
            ],
            recommends: 1,
            why: "The first case is still open.".to_string(),
            pause: None,
        },
    };
    let denied = asks(&mut h, keeping);
    let result = h.act_batch(keeping, denied, "Choose the scope.", vec![ask(item), ask(other)]);
    assert_eq!(refusals(&result), [out(1, OutOfReach::OtherProject(other))]);
    assert!(h.d().work(work).unwrap().work.talked.is_empty());
    assert!(h.d().work(other_work).unwrap().work.talked.is_empty());

    let call = asks(&mut h, keeping);
    let result = h.act_batch(keeping, call, "Choose the scope.", vec![ask(item)]);
    assert!(result.made(), "{result:?}");
    let kept = h.d().work(work).unwrap();
    assert_eq!(kept.work.records.pauses, before.pauses);
    assert_eq!(kept.work.records.started, before.started);
    let pending: Vec<_> = work::talk::pending(kept.work).collect();
    let [(1, question)] = pending.as_slice() else {
        panic!("expected one pending question: {pending:?}");
    };
    assert_eq!(question.ask, "Which case should the follow-up study?");
    let message = kept.work.talked.first().unwrap();
    let actor = &kept.work.acted_for(message.at).unwrap().by;
    assert!(
        matches!(
            actor,
            Actor::Architect { project, work, call: made_by, .. }
                if kept.item.project.as_ref() == Some(project) && *work == keeping.0 && *made_by == call
        ),
        "{actor:?}"
    );
    h.on(
        work,
        Event::AnsweredInTalk {
            message: 1,
            version: 1,
            option: 2,
        },
    );
    let kept = h.d().work(work).unwrap();
    assert_eq!(kept.work.records.pauses, before.pauses);
    assert_eq!(kept.work.records.started, before.started);
    assert_eq!(work::talk::answer(kept.work, 1, 1).unwrap().option, 2);
    assert!(work::talk::pending(kept.work).next().is_none());
}

// A question of whether an item starts is asked only of an item on hold, and choosing to start it lifts the item's
// hold. Fails where it is asked of an item that is not on hold, or the answer leaves the hold in place.
#[test]
fn a_start_question_is_asked_only_of_an_item_on_hold_and_choosing_to_start_lifts_the_hold() {
    let mut h = harness();
    let (home, keeping) = root(&mut h);
    let (item, work) = under(&mut h, "Study the first case", home);
    let ask = || BatchAct::AskItem {
        item: Named::Item(item),
        question: start_choice(),
    };
    let call = asks(&mut h, keeping);
    let result = h.act_batch(keeping, call, "Ask whether it starts.", vec![ask()]);
    assert_eq!(refusals(&result), [out(0, OutOfReach::NotOnHold(item))]);
    assert!(h.d().work(work).unwrap().work.talked.is_empty());

    h.change(
        item,
        ItemChange::Hold(Some("The owner decides whether it starts.".to_string())),
    );
    let call = asks(&mut h, keeping);
    let result = h.act_batch(keeping, call, "Ask whether it starts.", vec![ask()]);
    assert!(result.made(), "{result:?}");
    let answer = |option| Event::AnsweredInTalk {
        message: 1,
        version: 1,
        option,
    };
    h.on(work, answer(1));
    assert_eq!(h.d().work(work).unwrap().item.hold, None);
}

// A start question is judged against the hold the acts before it leave, as every act of a batch is: an item put on
// hold earlier in the batch, one the batch adds included, is on hold for it. Fails where it is judged against the hold
// the store had when the batch began, which refuses the whole batch for an item that is not on hold.
#[test]
fn a_start_question_is_taken_after_a_hold_of_the_same_batch() {
    let mut h = harness();
    let (home, keeping) = root(&mut h);
    let (item, work) = under(&mut h, "Study the first case", home);
    let call = asks(&mut h, keeping);
    let acts = vec![
        BatchAct::Change {
            item: Named::Item(item),
            change: Changing::Hold(Some("The owner decides whether it starts.".to_string())),
        },
        BatchAct::AskItem {
            item: Named::Item(item),
            question: start_choice(),
        },
    ];
    let result = h.act_batch(keeping, call, "Hold it and ask whether it starts.", acts);
    assert!(result.made(), "{:?}", refusals(&result));
    assert!(h.d().work(work).unwrap().item.hold.is_some());
    h.on(
        work,
        Event::AnsweredInTalk {
            message: 1,
            version: 1,
            option: 1,
        },
    );
    assert_eq!(h.d().work(work).unwrap().item.hold, None);
}

// The same for an item the batch adds and holds itself.
#[test]
fn a_start_question_is_taken_for_an_item_the_batch_adds_and_holds() {
    let mut h = harness();
    let (home, keeping) = root(&mut h);
    let call = asks(&mut h, keeping);
    let added = next_item(&h);
    let acts = vec![
        adding("Study the first case", "plain", vec![Named::Item(home)]),
        BatchAct::Change {
            item: Named::Added(0),
            change: Changing::Hold(Some("The owner decides whether it starts.".to_string())),
        },
        BatchAct::AskItem {
            item: Named::Added(0),
            question: start_choice(),
        },
    ];
    let result = h.act_batch(keeping, call, "Add it, hold it and ask whether it starts.", acts);
    assert!(result.made(), "{:?}", refusals(&result));
    let kept = crate::support::every(h.d())
        .find(|kept| kept.head.item == added)
        .expect("the added item's work");
    assert!(kept.item.hold.is_some());
    assert_eq!(work::talk::pending(kept.work).count(), 1);
}

// A start question follows the order of the acts: asked before the hold, or after the batch lifts the item's hold, the
// item is not on hold for it. Fails where the question is judged by the store's hold alone or by the batch's end.
#[test]
fn a_start_question_is_refused_before_a_hold_and_after_a_lift_of_the_same_batch() {
    let mut h = harness();
    let (home, keeping) = root(&mut h);
    let (item, work) = under(&mut h, "Study the first case", home);
    let ask = || BatchAct::AskItem {
        item: Named::Item(item),
        question: start_choice(),
    };
    let hold = BatchAct::Change {
        item: Named::Item(item),
        change: Changing::Hold(Some("The owner decides whether it starts.".to_string())),
    };
    let call = asks(&mut h, keeping);
    let result = h.act_batch(keeping, call, "Ask, then hold.", vec![ask(), hold]);
    assert_eq!(refusals(&result), [out(0, OutOfReach::NotOnHold(item))]);
    assert!(h.d().work(work).unwrap().item.hold.is_none());

    h.change(
        item,
        ItemChange::Hold(Some("The owner decides whether it starts.".to_string())),
    );
    let lift = BatchAct::Change {
        item: Named::Item(item),
        change: Changing::Hold(None),
    };
    let call = asks(&mut h, keeping);
    let result = h.act_batch(keeping, call, "Lift the hold, then ask.", vec![lift, ask()]);
    assert_eq!(refusals(&result), [out(1, OutOfReach::NotOnHold(item))]);
    assert!(h.d().work(work).unwrap().item.hold.is_some());
    assert!(h.d().work(work).unwrap().work.talked.is_empty());
}

// The architect withdraws its item question, while the owner has not chosen, with a reason: it leaves the owner's
// waits with the reason kept, and no option of it can be chosen. A message that asks nothing, a reason of no words,
// a question withdrawn already and one answered are refused. Fails where the question still waits for the owner, where
// a late choice is taken, or where one of those is taken.
#[test]
fn the_architect_withdraws_an_item_question_the_owner_has_not_answered() {
    let mut h = harness();
    let (home, keeping) = root(&mut h);
    let (item, work) = under(&mut h, "Study the first case", home);
    let ask = || BatchAct::AskItem {
        item: Named::Item(item),
        question: start_choice(),
    };
    h.change(
        item,
        ItemChange::Hold(Some("The owner decides whether it starts.".to_string())),
    );
    let call = asks(&mut h, keeping);
    assert!(h.act_batch(keeping, call, "Ask.", vec![ask(), ask()]).made());
    let asks_owner = |h: &H, message| {
        (owner_waits(h, work).iter())
            .any(|wait| matches!(wait.ends, driver::owner::Ends::ItemAnswer { message: m, .. } if m == message))
    };
    assert!(asks_owner(&h, 1) && asks_owner(&h, 2));

    let withdraw = |message, reason: &str| BatchAct::WithdrawItemQuestion {
        item: Named::Item(item),
        message,
        reason: reason.to_string(),
    };
    let refused = |h: &mut H, act| {
        let call = asks(h, keeping);
        let result = h.act_batch(keeping, call, "Withdraw.", vec![act]);
        match result.refused.as_slice() {
            [one] => match &one.why {
                BatchRefused::Failed(Failed::Refused { refused, .. }) => refused.clone(),
                other => panic!("refused otherwise: {other:?}"),
            },
            other => panic!("expected one refusal: {other:?}"),
        }
    };
    assert_eq!(
        refused(&mut h, withdraw(9, "Settled.")),
        Refused::NoSuchQuestion("9".to_string())
    );
    assert_eq!(refused(&mut h, withdraw(1, " ")), Refused::SaysNothing);

    let call = asks(&mut h, keeping);
    let result = h.act_batch(
        keeping,
        call,
        "Withdraw.",
        vec![withdraw(1, "The other question settles it.")],
    );
    assert!(result.made(), "{:?}", refusals(&result));
    assert!(!asks_owner(&h, 1) && asks_owner(&h, 2));
    let withdrawn = Refused::NotTheLatest {
        question: "1".to_string(),
        version: 1,
        latest: None,
    };
    assert_eq!(refused(&mut h, withdraw(1, "Again.")), withdrawn);
    let late = Event::AnsweredInTalk {
        message: 1,
        version: 1,
        option: 1,
    };
    let now = Time(h.clock);
    match h.dm().happened_by(now, work, Some(&Acted::by(Actor::Owner)), late) {
        Err(Failed::Refused { refused, .. }) => assert_eq!(refused, withdrawn),
        other => panic!("the late choice is not refused: {other:?}"),
    }
    assert!(h.d().work(work).unwrap().item.hold.is_some());

    h.on(
        work,
        Event::AnsweredInTalk {
            message: 2,
            version: 1,
            option: 2,
        },
    );
    assert_eq!(
        refused(&mut h, withdraw(2, "Settled.")),
        Refused::AlreadyAnswered {
            question: "2".to_string(),
            option: 2,
        }
    );

    let kept = h.d().work(work).unwrap();
    assert_eq!(
        work::talk::withdrawn(kept.work, 1),
        Some("The other question settles it.")
    );
    assert!(work::talk::pending(kept.work).next().is_none());

    // A message that only says something asks nothing, though the talk holds it.
    h.on(
        work,
        Event::Talked {
            who: work::talk::Who::Architect,
            to: work::talk::Who::Owner,
            after: 0,
            text: "Both are settled.".to_string(),
        },
    );
    assert_eq!(
        refused(&mut h, withdraw(3, "Settled.")),
        Refused::NoSuchQuestion("3".to_string())
    );

    // The architect takes back questions of its own project's items alone.
    let theirs = root_of_two(&mut h);
    let other = h.d().work(theirs).expect("the other root").head.item;
    let call = asks(&mut h, keeping);
    let of_other = BatchAct::WithdrawItemQuestion {
        item: Named::Item(other),
        message: 1,
        reason: "Settled.".to_string(),
    };
    let result = h.act_batch(keeping, call, "Withdraw.", vec![of_other]);
    assert_eq!(refusals(&result), [out(0, OutOfReach::OtherProject(other))]);
}

pub(super) fn start_choice() -> work::talk::ItemQuestion {
    use work::talk::{ChoiceAction, ItemOption, ItemQuestion};
    ItemQuestion {
        version: 1,
        ask: "Should the item start?".to_string(),
        options: [
            ("Start", "The work begins.", ChoiceAction::Unhold),
            (
                "Keep on hold",
                "The work waits until the hold is lifted.",
                ChoiceAction::KeepOnHold,
            ),
            (
                "Cancel",
                "The item is cancelled before work begins.",
                ChoiceAction::Cancel,
            ),
        ]
        .into_iter()
        .map(|(does, follows, action)| ItemOption {
            way: Way {
                does: does.to_string(),
                follows: follows.to_string(),
            },
            action,
        })
        .collect(),
        recommends: 2,
        why: "The owner may need time to check.".to_string(),
        pause: None,
    }
}

// On the project's root the architect only says something in its talk and changes which items it depends on: a pause,
// a letting on, a cancel, a change of its title, a text written and a follow are each refused, all said at once; a
// talk and a dependency are made.
#[test]
fn on_the_root_only_a_talk_and_its_dependencies_are_taken() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    // The greeting stands under an item the root depends on, not under the root itself.
    let (parked, _) = under(&mut h, "Park the greeting", root);
    let (elsewhere, _) = h.add(NewItem {
        under: vec![parked],
        ..new_item("Greet the user", &[], "plain")
    });
    let call = asks(&mut h, keeper);
    let on_root = Named::Item(root);
    let acts = vec![
        BatchAct::Change {
            item: on_root,
            change: Changing::Hold(Some("Wait.".to_string())),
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
            to: work::talk::Who::Owner,
            wait: None,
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

// The batch is held to the same cancels as the store: an item of another project cancelled while a round of its work is
// under way is cancelled for its main dependency, so it stays under the cancelled item of its own project that depends
// on it, as one cancelled and ended does, though an open item of this project comes to depend on it. The dependency is
// made and draws nothing under the project's item. Fails where the batch is refused as drawing x under the project,
// which the driver predicts where it reads x by how its work stands and not by its cancel.
#[test]
fn a_dependency_on_another_projects_item_cancelled_with_its_round_under_way_is_made_as_the_store_leaves_it() {
    let mut h = H::with(vec![plain(), deliver(), keeper(), splitting(), short()]);
    // The calls that make the items are checked by other tests: the batch checks all the store holds, once.
    h.checking = false;
    let (root, keeper) = root(&mut h);
    let (own, _) = under(&mut h, "Greet the user", root);
    let (home, _) = of_another_project(&mut h, "Say goodbye");
    let (x, x_work) = h.add(NewItem {
        project: "two".to_string(),
        under: vec![home],
        ..new_item("Say it in full", &[], "short")
    });
    assert_eq!(rounds(&h.let_on(x_work)).len(), 1, "the round of x begins");
    // The round of x is not stopped, so its work has not ended while its item is cancelled.
    h.changes(vec![(x, Asked::Cancel), (home, Asked::Cancel)])
        .expect("x and its home are cancelled");
    let call = asks(&mut h, keeper);
    h.checking = true;
    assert_eq!(h.d().main_dependent(x), Some(home));
    let acts = vec![BatchAct::Change {
        item: Named::Item(own),
        change: Changing::DependsOn(Named::Item(x)),
    }];
    let batched = h.act_batch(keeper, call, "The greeting waits for the full goodbye.", acts);
    assert!(batched.made(), "{batched:?}");
    assert!(item(&h, own).depends_on.contains(&x));
    assert_eq!(h.d().main_dependent(x), Some(home));
}

// An item cancelled while a round of its work is under way is not reopened by a batch: its work has not ended, so the
// cancel that stands is not one an act ends, and the main dependency the batch leaves is read from that cancel as the
// store reads it. Fails where the reopen is taken, which would leave the item open in the batch's copies while the
// store still holds the cancel.
#[test]
fn a_batch_does_not_reopen_an_item_cancelled_with_its_round_under_way() {
    let mut h = H::with(vec![plain(), deliver(), keeper(), splitting(), short()]);
    h.checking = false;
    let (root, keeper) = root(&mut h);
    let (x, x_work) = h.add(NewItem {
        under: vec![root],
        ..new_item("Greet the user", &[], "short")
    });
    let begun = h.d().work(x_work).expect("x's work").work.records.rounds.len();
    assert_eq!(
        begun, 1,
        "the round of x begins as x is added under the root, which runs"
    );
    h.changes(vec![(x, Asked::Cancel)]).expect("x is cancelled");
    let call = asks(&mut h, keeper);
    h.checking = true;
    let acts = vec![BatchAct::Change {
        item: Named::Item(x),
        change: Changing::Reopen,
    }];
    let batched = h.act_batch(keeper, call, "Take it up again.", acts);
    assert_eq!(
        refusals(&batched),
        [(
            Some(0),
            BatchRefused::Failed(Failed::NotChanged {
                asked: 1,
                refused: vec![driver::NotMade {
                    at: 0,
                    item: x,
                    why: driver::changes::Refused::Unchangeable(driver::Unchangeable::NotCancelled),
                }],
            })
        )]
    );
}

// The architect writes the blocks people write and no other: the step an outside item stands for is written by the
// overseer, or by the owner on the page, and the architect's write of it is refused with the block's name, the work left
// as it was. Fails where the architect's write of the overseer's block is taken or is refused for another reason.
#[test]
fn the_architect_writes_no_block_that_only_the_overseer_and_the_owner_write() {
    let mut h = H::with(vec![plain(), deliver(), keeper(), outside()]);
    let (root, keeper) = root(&mut h);
    let (step_item, step) = h.add(NewItem {
        under: vec![root],
        ..new_item("Make the runner group", &[], "outside")
    });
    h.let_on(step);
    let call = asks(&mut h, keeper);
    let acts = vec![BatchAct::Write {
        item: Named::Item(step_item),
        block: BlockId::from("outside_step"),
        content: "Done.".to_string(),
    }];
    let batched = h.act_batch(keeper, call, "Say it is done.", acts);
    assert_eq!(
        refusals(&batched),
        [out(0, OutOfReach::NotYours(BlockId::from("outside_step")))]
    );
    let records = &h.d().work(step).expect("the step").work.records;
    assert!(
        (records.written.iter()).all(|written| written.block != BlockId::from("outside_step")),
        "the block was written"
    );
}

// A choice that people write, such as the owner's confirmation that a step is done, is not the architect's to write
// either: its write is refused with the block's name, here and not by the engine's check of the value, the work left as
// it was. Fails where the write is passed on and refused for another reason, or taken.
#[test]
fn the_architect_writes_no_choice_even_where_people_write_it() {
    let mut h = H::with(vec![plain(), deliver(), keeper(), outside()]);
    let (root, keeper) = root(&mut h);
    let (step_item, step) = h.add(NewItem {
        under: vec![root],
        ..new_item("Make the runner group", &[], "outside")
    });
    h.let_on(step);
    let call = asks(&mut h, keeper);
    let acts = vec![BatchAct::Write {
        item: Named::Item(step_item),
        block: BlockId::from("owner_done"),
        content: "done".to_string(),
    }];
    let batched = h.act_batch(keeper, call, "Say it is done.", acts);
    assert_eq!(
        refusals(&batched),
        [out(0, OutOfReach::NotYours(BlockId::from("owner_done")))]
    );
    let records = &h.d().work(step).expect("the step").work.records;
    assert!(
        (records.written.iter()).all(|written| written.block != BlockId::from("owner_done")),
        "the block was written"
    );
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

// A work the engine paused, as it does a work a round of which failed, is let on by the owner alone: the architect's
// letting on is refused.
#[test]
fn a_work_the_engine_paused_is_let_on_by_the_owner_alone() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, work) = under(&mut h, "Greet the user", root);
    let call = asks(&mut h, keeper);
    h.on(work, engine_pause("A round of it failed."));
    let held = decide::pause(&h.d().work(work).expect("the work").work.records).expect("the work is paused");
    assert_eq!(held.by, Pauser::Engine);
    let acts = vec![BatchAct::Resume { item: Named::Item(own) }];
    let batched = h.act_batch(keeper, call, "Go on.", acts);
    assert_eq!(refusals(&batched), [out(0, OutOfReach::HeldByEngine(own))]);
}

// An item of another project that no item of its own project depends on, as that project's root, would be drawn under
// the item of this project that came to depend on it, as the store makes the first dependency on an item its main one:
// the dependency is refused, saying which item would stand under which, and nothing is made. Fails where only a
// dependency asked as the main one is refused.
#[test]
fn a_dependency_that_would_draw_another_projects_item_under_the_projects_is_refused() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, _) = under(&mut h, "Greet the user", root);
    let theirs = root_of_two(&mut h);
    let other = h.d().work(theirs).expect("the root of two").head.item;
    let call = asks(&mut h, keeper);
    let acts = vec![BatchAct::Change {
        item: Named::Item(own),
        change: Changing::DependsOn(Named::Item(other)),
    }];
    let batched = h.act_batch(keeper, call, "The greeting waits for the project two.", acts);
    let drawn = OutOfReach::DrawnUnder {
        item: other,
        under: own,
    };
    assert_eq!(refusals(&batched), [(None, BatchRefused::OutOfReach(drawn))]);
    assert!(!item(&h, own).depends_on.contains(&other), "the dependency was made");
}

// A cancelled item of another project stays under the cancelled item of its own project that depends on it, its home
// here, though an open item of this project comes to depend on it: the dependency is made, and draws nothing under the
// project's item. Fails where the store moves the cancelled item under the open one, which the batch then refuses as
// drawing another project's item under the project's.
#[test]
fn a_dependency_on_another_projects_cancelled_item_under_a_cancelled_item_of_its_own_is_made() {
    let mut h = harness();
    // The calls that make the items are checked by other tests: the batch checks all the store holds, once.
    h.checking = false;
    let (root, keeper) = root(&mut h);
    let (own, _) = under(&mut h, "Greet the user", root);
    let (other, _) = of_another_project(&mut h, "Say goodbye");
    let home = h.homes[&other];
    let cancels = vec![(other, driver::Asked::Cancel), (home, driver::Asked::Cancel)];
    h.changes(cancels)
        .expect("the item of the other project and its home are cancelled");
    let call = asks(&mut h, keeper);
    h.checking = true;
    assert_eq!(h.d().main_dependent(other), Some(home));
    let acts = vec![BatchAct::Change {
        item: Named::Item(own),
        change: Changing::DependsOn(Named::Item(other)),
    }];
    let batched = h.act_batch(keeper, call, "The greeting waits for the goodbye.", acts);
    assert!(batched.made(), "{batched:?}");
    assert!(item(&h, own).depends_on.contains(&other));
    assert_eq!(h.d().main_dependent(other), Some(home));
}

// An item ends as merged outside the engine only by a pull request the project's host says is merged into its main,
// whatever commits of main the watch read: one the host refuses is refused with its reason, and one it says is merged
// ends the item. Fails where any number is taken, which ended an item for good by a pull request that never merged, or
// where the watch's commits decide.
#[test]
fn merged_outside_is_refused_for_a_pull_request_the_host_does_not_say_is_merged() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, _) = under(&mut h, "Greet the user", root);
    let merged = || {
        vec![BatchAct::Change {
            item: Named::Item(own),
            change: Changing::MergedOutside(12),
        }]
    };
    let open = driver::batch::MergedSaid::from([(12, Err("pull request 12 is still open".to_string()))]);
    let call = asks(&mut h, keeper);
    let batched = h.act_batch_told(keeper, call, "It merged by hand.", merged(), &open);
    let unmerged = OutOfReach::Unmerged {
        pull: 12,
        why: "pull request 12 is still open".to_string(),
    };
    assert_eq!(refusals(&batched), [out(0, unmerged)]);
    let said = driver::batch::MergedSaid::from([(12, Ok(()))]);
    let call = asks(&mut h, keeper);
    let batched = h.act_batch_told(keeper, call, "It merged by hand.", merged(), &said);
    assert!(batched.made(), "{batched:?}");
}

/// A question the cell asks, with two options, waiting for the answer, recommending the first.
fn asked(name: &str) -> Question {
    asked_recommending(name, Some(1))
}

/// A question the cell asks, with two options, waiting for the answer, recommending this one, or none.
fn asked_recommending(name: &str, recommends: Option<u64>) -> Question {
    Question::Asked {
        name: name.to_string(),
        waits: true,
        recommends,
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

/// A project's root and an item of it on a flow whose cell asks two questions of the owner, `split`, which its file names
/// as the question in which it asks how its work is to be split, and `other`, both waiting for the answer: the item, its
/// work, the root's work, and the version of each question, in that order.
fn asking(h: &mut H) -> (ItemNumber, WorkNumber, WorkNumber, u64, u64) {
    asking_with(h, asked("other"))
}

/// As [`asking`], with this question in the place of the question `other`.
fn asking_with(h: &mut H, other: Question) -> (ItemNumber, WorkNumber, WorkNumber, u64, u64) {
    let (root, keeper) = root(h);
    let (planned, work) = h.add(NewItem {
        under: vec![root],
        ..new_item("Plan the greeting", &[], "splitting")
    });
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![asked("split"), other];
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
    (planned, work, keeper, split, other)
}

/// The batch's act that answers the question of the item with this option.
fn answering(item: ItemNumber, question: &str, version: u64, option: u64) -> Vec<BatchAct> {
    vec![BatchAct::Answer {
        item: Named::Item(item),
        question: question.to_string(),
        version,
        option,
    }]
}

// With the switch off, the architect answers only the question in which a cell asks how its work is to be split, told
// apart by the name the cell's file gives it, with any option: an answer to another question of the same cell is
// refused, saying the switch is off, and the answer to that one is made.
#[test]
fn with_the_switch_off_answer_takes_any_option_of_the_split_question_and_no_other_question() {
    let mut h = harness();
    let (planned, work, keeper, split, other) = asking(&mut h);
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(keeper, call, "Answer the other.", answering(planned, "other", other, 1));
    assert_eq!(
        refusals(&batched),
        [out(0, OutOfReach::AnsweringOff("other".to_string()))]
    );
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(
        keeper,
        call,
        "Split it the long way.",
        answering(planned, "split", split, 2),
    );
    assert!(batched.made(), "{batched:?}");
    let answers = &h.d().work(work).expect("the work").work.records.answers;
    assert_eq!(answers.len(), 1);
    assert_eq!(
        answers[0].option, 2,
        "the split question is answered with the option the architect takes"
    );
}

// With the switch on, the architect answers a question with the option its asker recommends, for the batch's reason:
// the answer keeps the reason, and the work keeps that the architect of the project made it, with its run and call.
// Fails where the answer is refused, keeps no reason, or is kept as the owner's.
#[test]
fn with_the_switch_on_answer_takes_the_recommended_option_for_the_batchs_reason_as_the_architects() {
    let mut h = harness();
    let (planned, work, keeper, _, other) = asking(&mut h);
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let why = "The short way is what the asker recommends, and it reads best.";
    let batched = h.act_batch(keeper, call, why, answering(planned, "other", other, 1));
    assert!(batched.made(), "{batched:?}");
    let kept = h.d().work(work).expect("the work");
    let answers = &kept.work.records.answers;
    assert_eq!(answers.len(), 1);
    assert_eq!((answers[0].option, answers[0].why.as_deref()), (1, Some(why)));
    let architect = Actor::Architect {
        project: PROJECT.to_string(),
        work: keeper.0,
        run: run_of(&h, keeper, call),
        call,
    };
    assert_eq!(
        kept.work.acted_for(answers[0].at).map(|acted| &acted.by),
        Some(&architect)
    );
}

// With the switch on, the architect answers with another option than the one its asker recommends, for the batch's
// reason, as it does with the recommended one: the answer is kept with the reason and the architect as its maker.
// Fails where such an answer is refused.
#[test]
fn with_the_switch_on_answer_takes_an_option_the_asker_does_not_recommend() {
    let mut h = harness();
    let (planned, work, keeper, _, other) = asking(&mut h);
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let why = "The long way is what the item needs.";
    let batched = h.act_batch(keeper, call, why, answering(planned, "other", other, 2));
    assert!(batched.made(), "{batched:?}");
    let kept = h.d().work(work).expect("the work");
    let answers = &kept.work.records.answers;
    assert_eq!(answers.len(), 1);
    assert_eq!((answers[0].option, answers[0].why.as_deref()), (2, Some(why)));
    assert!(matches!(
        kept.work.acted_for(answers[0].at).map(|acted| &acted.by),
        Some(Actor::Architect { .. })
    ));
}

// With the switch on, the architect answers a question whose asker recommends no option. Fails where it is refused.
#[test]
fn with_the_switch_on_answer_takes_an_option_of_a_question_that_recommends_none() {
    let mut h = harness();
    let (planned, work, keeper, _, other) = asking_with(&mut h, asked_recommending("other", None));
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(
        keeper,
        call,
        "The short way reads best.",
        answering(planned, "other", other, 1),
    );
    assert!(batched.made(), "{batched:?}");
    assert_eq!(h.d().work(work).expect("the work").work.records.answers.len(), 1);
}

// A question the files beside the flows say the owner alone answers is refused with the switch on, and another question
// of the same work is not. Fails where the question is answered, or the other is refused with it.
#[test]
fn with_the_switch_on_answer_refuses_a_question_only_the_owner_answers() {
    let mut flow = splitting();
    flow.owner_only_questions = vec!["other".to_string()];
    let mut h = H::with(vec![plain(), deliver(), keeper(), flow]);
    let (planned, _, keeper, split, other) = asking(&mut h);
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(keeper, call, "Agreed.", answering(planned, "other", other, 1));
    assert_eq!(
        refusals(&batched),
        [out(0, OutOfReach::OwnersOnly("other".to_string()))]
    );
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(keeper, call, "Agreed.", answering(planned, "split", split, 1));
    assert!(batched.made(), "{batched:?}");
}

// Read the asks file the flow uses, and compare two standing questions under the same switch.
#[test]
fn only_the_ordinary_wait_names_the_architect_when_the_merge_hold_also_stands() {
    let asks = flow::asks_file();
    let flow = splitting_with(&[(asks.as_str(), include_str!("../../../../../flow/agents/asks.toml"))]);
    let mut h = H::with(vec![plain(), deliver(), keeper(), flow]);
    let (root, _) = root(&mut h);
    let (_, work) = h.add(NewItem {
        under: vec![root],
        ..new_item("Plan the greeting", &[], "splitting")
    });
    h.set_architect_answers(true);
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![asked("hold_before_merge"), asked("ordinary")];
    h.returns(work, came);
    let driver = h.d();
    let at_once = driver.at_once();
    let view = driver.view_at(work, &at_once).expect("the work has a view");
    let kept = driver.work(work).expect("the work");
    let waits = driver.waits_on_owner_at(work, &view, driver.held_at(work, &at_once), &at_once);
    let recipients: BTreeMap<_, _> = waits
        .iter()
        .map(|wait| (wait.key.as_str(), driver.architect_for_wait(kept, &wait.ends)))
        .collect();
    assert_eq!(recipients.get("answer-hold_before_merge"), Some(&None));
    assert_eq!(recipients.get("answer-ordinary"), Some(&Some(PROJECT)));
}

// The root of the project is no item an act answers on, with the switch on as with it off: the question of whether to
// follow the architect's policy is asked on the root. Fails where an answer on the root is taken.
#[test]
fn with_the_switch_on_answer_on_the_root_is_refused() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(keeper, call, "Follow it.", answering(root, "follow", 1, 1));
    assert_eq!(refusals(&batched), [out(0, OutOfReach::OnRoot(root))]);
}

// A batch of an answer and then a remark on the same question is refused at the remark alone, the question as the
// answer before it in the batch would leave it being answered, and so the whole batch makes nothing: the question stays
// unanswered. Pins what the result of a refused batch tells (`relative`, `not_made` of `agents/tools/act.toml`). Fails
// where the answer is made, or the refusal is at the answer, or both are refused.
#[test]
fn an_answer_then_a_remark_on_the_same_question_is_refused_at_the_remark_and_the_question_stays_open() {
    let mut h = harness();
    let (planned, work, keeper, _, other) = asking(&mut h);
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let mut acts = answering(planned, "other", other, 1);
    acts.push(BatchAct::Remark {
        reservation: None,
        awaits: None,
        item: Named::Item(planned),
        question: "other".to_string(),
        version: other,
        text: "Chosen.".to_string(),
    });
    let batched = h.act_batch(keeper, call, "Answer and note.", acts);
    let at: Vec<Option<usize>> = refusals(&batched).into_iter().map(|(at, _)| at).collect();
    assert_eq!(at, [Some(1)], "{batched:?}");
    assert!(h.d().work(work).expect("the work").work.records.answers.is_empty());
}

// The owner may answer a question the architect answered, taking another option, and the answer is kept beside it: the
// work goes by the option last taken. Fails where the owner's answer is refused as already answered.
#[test]
fn the_owner_may_take_another_option_than_the_one_the_architect_answered_with() {
    let mut h = harness();
    let (planned, work, keeper, _, other) = asking(&mut h);
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(keeper, call, "Agreed.", answering(planned, "other", other, 1));
    assert!(batched.made(), "{batched:?}");
    h.on(
        work,
        Event::Answer {
            question: "other".to_string(),
            version: other,
            option: 2,
            why: None,
        },
    );
    let answers = &h.d().work(work).expect("the work").work.records.answers;
    assert_eq!(answers.iter().map(|a| a.option).collect::<Vec<_>>(), [1, 2]);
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

// A call the loop refuses before reading a batch of it, a second batch of one return here, is answered with the words
// it is given and kept as a refused batch, so that the owner's page draws it as refused; after a stop it reads the same.
// Fails where such a call keeps no outcome, which the page would draw as not known, or loses its answer.
#[test]
fn a_call_refused_before_its_batch_is_read_is_answered_and_kept_as_refused() {
    let mut h = harness();
    let (_, keeper) = root(&mut h);
    let calls = asks_many(&mut h, keeper, 2);
    h.act_batch(keeper, calls[0], "Nothing yet.", Vec::new());
    let words = "Nothing was done: one return holds one batch of `act`, and this is a second.".to_string();
    h.refuse_batch_call(keeper, calls[1], &words);
    let kept = h.d().work(keeper).expect("the root").work;
    assert_eq!(
        kept.results
            .get(&calls[1])
            .map(|r| r.read().expect("the text is held").to_string()),
        Some(words)
    );
    let refused = BatchOutcome {
        made: false,
        adds: Vec::new(),
    };
    let outcomes = |h: &H| h.d().batch_outcomes(keeper, &calls).expect("the store reads");
    let made = BatchOutcome {
        made: true,
        adds: Vec::new(),
    };
    let both = BTreeMap::from([(calls[0], made), (calls[1], refused)]);
    assert_eq!(outcomes(&h), both);
    h.restart();
    assert_eq!(outcomes(&h), both);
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

/// The flow of a project's root that keeps what other projects' architects say to its architect, as the repository's
/// file of that record defines it: one agent's cell, which runs as the root is let on and may ask for calls.
fn telling_keeper() -> Compiled {
    let flow = r#"
        name = "keeper"
        root = true
        order = ["keep"]
        data = ["architects"]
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
            "../data/architects.toml",
            include_str!("../../../../../flow/data/architects.toml"),
        ),
    ];
    let keep = r#"
        title = "Keep"
        kind = "agent"
        line = "main"
        task = "Keep the project's items."
        watches = ["start", "architects"]
        reads = ["notes"]
        outputs = ["notes"]

        [kinds]
        start = "last_and_latest"
        architects = { latest_entries = 20 }
        notes = "latest"
    "#;
    let source = Source {
        flow: flow.to_string(),
        cells: test_support::texts(&[("keep", keep)]),
        files: beside_with(&parts),
    };
    let mut has = has();
    has.sources.insert(ARCHITECTS.to_string());
    has.texts = driver::texts();
    compile(&source, &has).expect("the flow of the architect that is told compiles")
}

/// The root of the project `two`, on the flow of its architect, added by the owner and left paused.
fn root_of_two(h: &mut H) -> WorkNumber {
    let (_, work) = h.add(NewItem {
        root: true,
        project: "two".to_string(),
        ..new_item("Keep the project two", &[], "keeper")
    });
    work
}

/// Whether the root's call is given to be answered.
fn given(h: &H, root: WorkNumber, call: HaltId) -> bool {
    (h.d().pending().iter())
        .any(|todo| todo.work == root && matches!(todo.effect, Effect::Halt { halt, .. } if halt == call))
}

// A batch tells the architect of another project something: one entry of what other projects' architects said, in the
// words of the record's file, is added to that project's root and kept with the batch, and none to the project's own
// root. Fails where the entry is not added or kept, is added twice, or is added to the project's own root.
#[test]
fn tell_adds_one_entry_to_the_other_projects_root_and_none_to_its_own() {
    let mut h = H::with(vec![telling_keeper(), plain()]);
    let (_, ours) = root(&mut h);
    let theirs = root_of_two(&mut h);
    let call = asks(&mut h, ours);
    let acts = vec![BatchAct::Tell {
        to: Hearer::Architect("two".to_string()),
        words: "Our greeting needs your goodbye first.".to_string(),
    }];
    let batched = h.act_batch(ours, call, "The greeting waits for the goodbye.", acts);
    assert!(batched.made(), "{batched:?}");
    let told = format!("The architect of {PROJECT}:\n\nOur greeting needs your goodbye first.");
    assert_eq!(entries(&h, theirs, ARCHITECTS), [told]);
    assert_eq!(entries(&h, ours, ARCHITECTS), Vec::<String>::new());
    let kept = h.reader.load(theirs).expect("the work loads");
    let written = (kept.records.written.iter())
        .filter(|written| written.block.as_str() == ARCHITECTS)
        .count();
    assert_eq!(written, 1, "the entry is kept with the batch");
}

// Telling the architect of the project's own project, or of a project none of whose works keeps what other architects
// say, is refused, each said at once, and the batch makes nothing: not the add before them, nor an entry anywhere.
#[test]
fn tell_to_its_own_project_or_to_one_with_no_architect_is_refused_and_the_batch_makes_nothing() {
    let mut h = H::with(vec![telling_keeper(), plain()]);
    let (root, ours) = root(&mut h);
    let theirs = root_of_two(&mut h);
    let call = asks(&mut h, ours);
    let first = next_item(&h);
    let hello = |project: &str| BatchAct::Tell {
        to: Hearer::Architect(project.to_string()),
        words: "Hello.".to_string(),
    };
    let acts = vec![
        adding("Greet the user", "plain", vec![Named::Item(root)]),
        hello("two"),
        hello(PROJECT),
        hello("three"),
    ];
    let batched = h.act_batch(ours, call, "Say hello.", acts);
    assert_eq!(
        refusals(&batched),
        [
            out(2, OutOfReach::OwnProject),
            out(3, OutOfReach::NoArchitect("three".to_string())),
        ]
    );
    assert!(h.d().works().all(|kept| kept.head.item < first), "the add was made");
    assert_eq!(entries(&h, theirs, ARCHITECTS), Vec::<String>::new());
    assert_eq!(entries(&h, ours, ARCHITECTS), Vec::<String>::new());
}

/// The messages between the overseer and the project's architect, the latest first, as the store keeps them.
fn overseer_messages(h: &H) -> Vec<store::OverseerMessage> {
    let messages = store::OverseerMessages::open(&h.db.path).expect("the overseer's messages open");
    let page = messages.page(PROJECT, u64::MAX, 10);
    page.expect("the overseer's messages are read").messages
}

/// Tells the overseer these words.
fn to_the_overseer(words: &str) -> BatchAct {
    BatchAct::Tell {
        to: Hearer::Overseer,
        words: words.to_string(),
    }
}

// A batch that tells the overseer something keeps one request among the overseer's messages, made by the project's
// architect with its call, and writes it as no entry of what architects said, while a tell to another project's
// architect in the same batch writes its entry there. Fails where the request is not kept, is kept twice, names another
// maker or other words, or where it is written as an entry.
#[test]
fn tell_to_the_overseer_keeps_one_request_and_writes_no_entry() {
    let mut h = H::with(vec![telling_keeper(), plain()]);
    let (_, ours) = root(&mut h);
    let theirs = root_of_two(&mut h);
    let call = asks(&mut h, ours);
    let acts = vec![
        to_the_overseer("Install the linker on the CI machine."),
        BatchAct::Tell {
            to: Hearer::Architect("two".to_string()),
            words: "Hello.".to_string(),
        },
    ];
    let batched = h.act_batch(ours, call, "The build needs the linker.", acts);
    assert!(batched.made(), "{batched:?}");
    let kept = overseer_messages(&h);
    assert_eq!(kept.len(), 1, "{kept:?}");
    let request = &kept[0];
    assert_eq!(
        (request.n, request.side, request.after, request.answered),
        (1, store::OverseerSide::Architect, None, false)
    );
    assert_eq!(request.text, "Install the linker on the CI machine.");
    assert!(
        matches!(&request.by, Actor::Architect { project, work, call: asked, .. }
            if project == PROJECT && *work == ours.0 && *asked == call),
        "{:?}",
        request.by
    );
    assert_eq!(entries(&h, ours, ARCHITECTS), Vec::<String>::new());
    assert_eq!(
        entries(&h, theirs, ARCHITECTS),
        [format!("The architect of {PROJECT}:\n\nHello.")]
    );
}

// A batch refused for any of its acts keeps no request of the overseer it makes: a batch keeps all of it or none.
// Fails where the request is kept.
#[test]
fn a_refused_batch_keeps_no_request_of_the_overseer() {
    let mut h = H::with(vec![telling_keeper(), plain()]);
    let (_, ours) = root(&mut h);
    let call = asks(&mut h, ours);
    let acts = vec![
        to_the_overseer("Start the engine again."),
        BatchAct::Tell {
            to: Hearer::Architect(PROJECT.to_string()),
            words: "Hello.".to_string(),
        },
    ];
    let batched = h.act_batch(ours, call, "Say hello.", acts);
    assert_eq!(refusals(&batched), [out(1, OutOfReach::OwnProject)]);
    assert_eq!(overseer_messages(&h), Vec::new());
}

// A stop as the store keeps the request keeps nothing of the batch: not the item it adds before it, nor the request.
// Opened again, the call is given again, to make the batch whole. Fails where the add or the request outlives the
// stop, or where the call is not given again. That a call given again makes its batch once is held for every batch by
// `a_call_answered_before_a_stop_is_not_given_again_and_its_batch_is_not_made_twice`.
#[test]
fn a_stop_as_the_request_is_kept_keeps_nothing_of_the_batch_and_the_call_is_given_again() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let call = asks(&mut h, keeper);
    let works = h.reader.works().expect("the works are read").len();
    h.arm(Plan::Fail {
        op: Some(Op::OverseerRequest),
        n: 1,
        on: false,
    });
    let acts = vec![
        adding("Greet the user", "plain", vec![Named::Item(root)]),
        to_the_overseer("Raise the limit of GitHub's API."),
    ];
    let now = h.now();
    let done = (h.dm()).act_batch(now, (keeper, call), "Greet.", acts, &Default::default(), |b| {
        format!("{b:?}")
    });
    assert!(
        matches!(done, Err(Failed::Stopped { kept: false, .. })),
        "the driver did not stop having kept nothing: {done:?}"
    );
    assert_eq!(h.ops(), [Op::Add, Op::Change, Op::OverseerRequest]);
    assert_eq!(
        h.reader.works().expect("the works are read").len(),
        works,
        "the add is kept"
    );
    assert_eq!(overseer_messages(&h), Vec::new());
    h.restart();
    assert!(given(&h, keeper, call), "the call is given again");
}

/// An observation as the tests read it: its title, the project it is of, the project that reported it, its tags and
/// its text.
type Observed = (Option<String>, Option<String>, Option<String>, Vec<String>, String);

/// Each observation not deleted, as the store holds it, the newest first.
fn observed(h: &H) -> Vec<Observed> {
    let all = Observations::open(&h.db.path).expect("the observations open").all();
    (all.expect("the observations are read").into_iter())
        .map(|o| (o.title, o.project, o.reported_by, o.tags, o.text))
        .collect()
}

// An observation the architect adds is of its project and reported by it; one of a fault of the flow or the engine is
// of the engine's project, still reported by the architect's. Both are kept with the batch, and no work is named. An
// observation with no title or with a tag none may carry is refused, nothing of its batch being kept.
#[test]
fn observe_adds_the_projects_observation_and_a_fault_of_the_flow_to_the_engines_project() {
    let mut h = harness();
    let (_, keeper) = root(&mut h);
    let call = asks(&mut h, keeper);
    let acts = vec![
        BatchAct::Observe(Observing {
            title: "The greeting is slow".to_string(),
            tags: vec!["speed".to_string()],
            text: "The greeting takes a second.".to_string(),
            of: None,
        }),
        BatchAct::Observe(Observing {
            title: "The act says too little".to_string(),
            tags: Vec::new(),
            text: "A refusal names no act.".to_string(),
            of: Some("engine".to_string()),
        }),
    ];
    let batched = h.act_batch(keeper, call, "Keep what was seen.", acts);
    assert!(batched.made(), "{batched:?}");
    let ours = Some(PROJECT.to_string());
    let wanted = vec![
        (
            Some("The act says too little".to_string()),
            Some("engine".to_string()),
            ours.clone(),
            Vec::new(),
            "A refusal names no act.".to_string(),
        ),
        (
            Some("The greeting is slow".to_string()),
            ours.clone(),
            ours,
            vec!["speed".to_string()],
            "The greeting takes a second.".to_string(),
        ),
    ];
    assert_eq!(observed(&h), wanted);
    let all = Observations::open(&h.db.path).expect("the observations open").all();
    assert!(
        all.expect("the observations are read")
            .iter()
            .all(|o| o.engine_work.is_none() && o.round.is_none()),
        "an observation the architect adds names no work"
    );
    let call = asks(&mut h, keeper);
    let acts = vec![
        BatchAct::Observe(Observing {
            title: " ".to_string(),
            text: "Something.".to_string(),
            ..Observing::default()
        }),
        BatchAct::Observe(Observing {
            title: "Something".to_string(),
            tags: vec!["a tag".to_string()],
            text: "Something.".to_string(),
            of: None,
        }),
    ];
    let batched = h.act_batch(keeper, call, "Keep more.", acts);
    assert_eq!(
        refusals(&batched),
        [
            (Some(0), BatchRefused::Failed(Failed::BlankTitle)),
            (Some(1), BatchRefused::Failed(Failed::BadTag("a tag".to_string()))),
        ]
    );
    assert_eq!(observed(&h), wanted, "a refused batch adds an observation");
}

/// Adds an observation of this project, reported by it, with this title; gives its number.
fn an_observation(h: &mut H, project: &str, title: &str) -> u64 {
    let observations = Observations::open(&h.db.path).expect("the observations open");
    let new = NewObservation {
        text: format!("{title}."),
        title: Some(title.to_string()),
        tags: Vec::new(),
        project: project.to_string(),
        reported_by: project.to_string(),
        engine_work: None,
    };
    let now = h.now();
    observations.add(&new, now).expect("the observation is added")
}

/// The numbers of the project's observations no item has taken in, the newest first.
fn untaken(h: &H) -> Vec<u64> {
    let selection = Selection {
        project: Some(PROJECT.to_string()),
        ..Selection::default()
    };
    let observations = Observations::open(&h.db.path).expect("the observations open");
    let listed = observations.list(&selection).expect("the observations are read");
    listed.shown.iter().map(|o| o.number).collect()
}

// The architect takes an observation of its project that no item has taken in into an item, one the same batch adds
// among them, and deletes another, for the batch's reason. It reaches no observation of another project, none taken
// in by an item not cancelled, none that is not there, and no item the batch cancels; it changes no observation twice
// in a batch. Each refusal is said at once, and the batch then changes no observation.
#[test]
fn observations_are_taken_in_or_deleted_and_only_the_projects_own_that_no_item_took_in() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (dropped, _) = under(&mut h, "Greet the user", root);
    let (kept, _) = under(&mut h, "Say goodbye", root);
    let a = an_observation(&mut h, PROJECT, "a");
    let b = an_observation(&mut h, PROJECT, "b");
    let theirs = an_observation(&mut h, "two", "c");
    let taken = an_observation(&mut h, PROJECT, "d");
    let observations = Observations::open(&h.db.path).expect("the observations open");
    let took = observations.change(
        "It is the goodbye's.",
        &[(taken, ObservationChange::TakenIn(kept))],
        h.now(),
    );
    assert_eq!(took.expect("the store answers"), Ok(vec![true]));
    let call = asks(&mut h, keeper);
    let acts = vec![
        BatchAct::Change {
            item: Named::Item(dropped),
            change: Changing::Cancel,
        },
        BatchAct::TakeIn {
            observation: a,
            item: Named::Item(dropped),
        },
        BatchAct::TakeIn {
            observation: theirs,
            item: Named::Item(kept),
        },
        BatchAct::Delete { observation: taken },
        BatchAct::Delete { observation: 999 },
        BatchAct::Delete { observation: b },
        BatchAct::TakeIn {
            observation: b,
            item: Named::Item(kept),
        },
    ];
    let batched = h.act_batch(keeper, call, "Tidy the observations.", acts);
    assert_eq!(
        refusals(&batched),
        [
            out(1, OutOfReach::Cancelled(dropped)),
            out(2, OutOfReach::OtherObservation(theirs)),
            out(
                3,
                OutOfReach::TakenIn {
                    observation: taken,
                    item: kept,
                }
            ),
            out(4, OutOfReach::OtherObservation(999)),
            (Some(6), BatchRefused::Twice(Twice::Observation(b))),
        ]
    );
    assert_eq!(untaken(&h), [b, a], "a refused batch changed an observation");
    let call = asks(&mut h, keeper);
    let acts = vec![
        adding("Speed up the greeting", "plain", vec![Named::Item(root)]),
        BatchAct::TakeIn {
            observation: a,
            item: Named::Added(0),
        },
        BatchAct::Delete { observation: b },
    ];
    let batched = h.act_batch(keeper, call, "The greeting is slow.", acts);
    assert!(batched.made(), "{batched:?}");
    assert_eq!(untaken(&h), Vec::<u64>::new());
    let all = Observations::open(&h.db.path).expect("the observations open").all();
    let all = all.expect("the observations are read");
    let of = |number: u64| all.iter().find(|o| o.number == number);
    assert_eq!(of(a).and_then(|o| o.taken_in_by), Some(batched.added[0]));
    assert!(of(b).is_none(), "the observation deleted is listed");
}

// The architect takes an observation of its project into an item of another project, which changes nothing of that
// item, but not into another project's root; once that item is cancelled, the observation is its project's to take in
// again. Fails where the batch is refused for the item's project, the root takes one in, an item there is none of goes
// unsaid beside another refusal, or a cancelled item keeps it.
#[test]
fn an_observation_is_taken_into_an_item_of_another_project_but_not_into_its_root() {
    let mut h = harness();
    let (_, keeper) = root(&mut h);
    let (their_root, _) = h.add(NewItem {
        project: "two".to_string(),
        root: true,
        ..new_item("Keep the other project", &[], "keeper")
    });
    let (other, _) = h.add(NewItem {
        project: "two".to_string(),
        under: vec![their_root],
        ..new_item("Say goodbye", &[], "plain")
    });
    let a = an_observation(&mut h, PROJECT, "a");
    let call = asks(&mut h, keeper);
    let take = |item| {
        vec![BatchAct::TakeIn {
            observation: a,
            item: Named::Item(item),
        }]
    };
    // An item there is none of is refused with the batch's other refusals, not only once they are mended.
    let none = ItemNumber(999);
    let acts = [take(their_root), take(none)].concat();
    let batched = h.act_batch(keeper, call, "Their root has it.", acts);
    assert_eq!(
        refusals(&batched),
        [
            out(0, OutOfReach::OnRoot(their_root)),
            (Some(1), BatchRefused::Failed(Failed::NoSuchItem(none))),
        ]
    );
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(keeper, call, "Their goodbye takes it up.", take(other));
    assert!(batched.made(), "{batched:?}");
    assert_eq!(untaken(&h), Vec::<u64>::new());
    let all = Observations::open(&h.db.path).expect("the observations open").all();
    let all = all.expect("the observations are read");
    assert_eq!(
        all.iter().find(|o| o.number == a).and_then(|o| o.taken_in_by),
        Some(other)
    );
    h.changes(vec![(other, Asked::Cancel)]).expect("the item is cancelled");
    assert_eq!(untaken(&h), [a]);
}

// An observation taken into an item that a later act of the same batch cancels is refused at the take-in, as one taken
// into an item an earlier act cancels is: the store judges the take-in by what the whole batch leaves. Nothing is kept,
// the call is answered with the refusal, and the driver goes on. Fails where a take-in is judged only against the acts
// before it, which let the store refuse the batch as it was kept and stop the driver, and at every start after.
#[test]
fn an_observation_taken_into_an_item_a_later_act_cancels_is_refused_and_the_driver_goes_on() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (dropped, _) = under(&mut h, "Greet the user", root);
    let a = an_observation(&mut h, PROJECT, "a");
    let call = asks(&mut h, keeper);
    let acts = vec![
        BatchAct::TakeIn {
            observation: a,
            item: Named::Item(dropped),
        },
        BatchAct::Change {
            item: Named::Item(dropped),
            change: Changing::Cancel,
        },
    ];
    let batched = h.act_batch(keeper, call, "The greeting goes into the goodbye.", acts);
    assert_eq!(refusals(&batched), [out(0, OutOfReach::Cancelled(dropped))]);
    assert!(h.d().fault().is_none(), "the driver stopped: {:?}", h.d().fault());
    assert_eq!(untaken(&h), [a], "a refused batch took the observation in");
    let kept = h.d().work(keeper).expect("the root").work;
    assert_eq!(
        kept.results
            .get(&call)
            .map(|r| r.read().expect("the text is held").to_string()),
        Some(format!("{batched:?}"))
    );
}

// A change of an observation the store still refuses as the batch is kept refuses the batch: nothing of it is kept,
// not the add before it, the call is answered with the refusal at its act, and the driver goes on, so that the call
// given again after a stop stops nothing. Fails where the store's refusal stops the driver, which then stopped again at
// every start, the call being given again each time.
#[test]
fn a_change_of_an_observation_the_store_refuses_as_the_batch_is_kept_refuses_the_batch_and_stops_nothing() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let a = an_observation(&mut h, PROJECT, "a");
    let call = asks(&mut h, keeper);
    let first = next_item(&h);
    h.arm(Plan::RefuseObservations);
    let acts = vec![
        adding("Greet the user", "plain", vec![Named::Item(root)]),
        BatchAct::Delete { observation: a },
    ];
    let batched = h.act_batch(keeper, call, "The greeting replaces it.", acts);
    assert_eq!(refusals(&batched), [out(1, OutOfReach::OtherObservation(a))]);
    assert!(h.d().fault().is_none(), "the driver stopped: {:?}", h.d().fault());
    assert!(h.d().works().all(|kept| kept.head.item < first), "the add was kept");
    // That the batch was refused is kept with its answer, and no add's number.
    let refused = BatchOutcome {
        made: false,
        adds: Vec::new(),
    };
    assert_eq!(
        h.d().batch_outcomes(keeper, &[call]).expect("the store reads"),
        BTreeMap::from([(call, refused)])
    );
    assert_eq!(untaken(&h), [a], "the observation was deleted");
    let kept = h.d().work(keeper).expect("the root").work;
    assert_eq!(
        kept.results
            .get(&call)
            .map(|r| r.read().expect("the text is held").to_string()),
        Some(format!("{batched:?}"))
    );
}

// A stop in the batch's write keeps nothing of it: the store fails as it keeps the pull requests the batch closes, the
// last of its writes, after the item, the observation added and the observation deleted were written in its scope. The
// driver says it kept nothing, and the store holds none of them; opened again, the call is given again.
#[test]
fn a_stop_in_the_batchs_write_keeps_neither_its_observations_nor_its_closes() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let path = h.db.path.clone();
    let observations = Observations::open(&path).expect("the observations open");
    let old = observations
        .add(
            &NewObservation {
                title: Some("Old".to_string()),
                text: "Old.".to_string(),
                tags: vec!["old-tag".to_string()],
                project: PROJECT.to_string(),
                reported_by: PROJECT.to_string(),
                engine_work: None,
            },
            h.now(),
        )
        .expect("the observation is added");
    let call = asks(&mut h, keeper);
    let works = h.reader.works().expect("the works are read").len();
    let records_and_indexes = || {
        let db = rusqlite::Connection::open(&path).expect("the database opens");
        [
            "observations",
            "observation_tagged",
            "observation_changes",
            "current_observations",
            "current_observation_tags",
        ]
        .map(|table| {
            let mut query = db
                .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
                .expect("the table is read");
            let columns = query.column_count();
            let rows = query
                .query_map([], |row| {
                    (0..columns)
                        .map(|column| row.get::<_, rusqlite::types::Value>(column))
                        .collect()
                })
                .expect("the rows are read")
                .collect::<rusqlite::Result<Vec<Vec<_>>>>()
                .expect("the rows are valid");
            (table, rows)
        })
    };
    let before = records_and_indexes();
    h.arm(Plan::Fail {
        op: Some(Op::PullClosing),
        n: 1,
        on: false,
    });
    let acts = vec![
        adding("Greet the user", "plain", vec![Named::Item(root)]),
        BatchAct::Observe(Observing {
            title: "Seen".to_string(),
            text: "Seen.".to_string(),
            tags: vec!["new-tag".to_string()],
            ..Observing::default()
        }),
        BatchAct::Delete { observation: old },
        BatchAct::ClosePull {
            pull: 12,
            said: "Closed: replaced.".to_string(),
        },
    ];
    let now = h.now();
    let done = (h.dm()).act_batch(now, (keeper, call), "Tidy.", acts, &Default::default(), |batched| {
        format!("{batched:?}")
    });
    assert!(
        matches!(done, Err(Failed::Stopped { kept: false, .. })),
        "the driver did not stop having kept nothing: {done:?}"
    );
    assert_eq!(h.ops(), [Op::Add, Op::Change, Op::PullClosing]);
    assert_eq!(
        h.reader.works().expect("the works are read").len(),
        works,
        "the add is kept"
    );
    let all = observations.all().expect("the observations are read");
    assert_eq!(all.len(), 1, "an observation the batch added or deleted is kept");
    assert_eq!(all[0].number, old);
    assert_eq!(all[0].tags, ["old-tag"]);
    for ((table, before), (_, after)) in before.into_iter().zip(records_and_indexes()) {
        assert_eq!(after, before, "the batch left changes in {table}");
    }
    assert_eq!(h.reader.pull_closings().expect("the closes are read"), Vec::new());
    let kept = h
        .reader
        .batch_outcomes(keeper, &[call])
        .expect("what came of the batch is read");
    assert!(kept.is_empty(), "what came of the batch was kept: {kept:?}");
    h.restart();
    assert!(given(&h, keeper, call), "the call is given again");
}

// A batch that closes a pull request is kept with what its result says of it, and its call waits, unanswered, for the
// host: through a stop the batch still waits and the call is given again; the call given again makes nothing again;
// and once the call has its result, nothing waits. Fails where the call is answered before the host said, where the
// batch is lost or made twice in a stop, or where it waits once answered.
#[test]
fn a_batch_that_closes_a_pull_request_waits_for_the_host_through_a_stop_and_is_made_once() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let call = asks(&mut h, keeper);
    let first = next_item(&h);
    let acts = vec![
        adding("Greet the user", "plain", vec![Named::Item(root)]),
        BatchAct::ClosePull {
            pull: 12,
            said: "Closed: replaced.".to_string(),
        },
    ];
    let batched = h.act_batch(keeper, call, "The old greeting is replaced.", acts.clone());
    assert!(batched.made() && batched.closing, "{batched:?}");
    let waiting = |h: &H| h.d().pull_closings().expect("the closes are read");
    let kept = waiting(&h);
    assert_eq!(kept.len(), 1, "{kept:?}");
    let close = PullClose {
        pull: 12,
        said: "Closed: replaced.".to_string(),
    };
    let (asking, made) = ((kept[0].work, kept[0].call), kept[0].made.clone());
    assert_eq!((asking, kept[0].project.as_str()), ((keeper, call), PROJECT));
    assert_eq!(
        (made.as_str(), kept[0].closes.as_slice()),
        (format!("{batched:?}").as_str(), [close].as_slice())
    );
    let root_work = h.d().work(keeper).expect("the root").work;
    assert_eq!(
        root_work.results.get(&call),
        None,
        "the call is answered before the host said"
    );
    h.restart();
    assert_eq!(waiting(&h), kept, "the batch does not wait through the stop");
    assert!(given(&h, keeper, call), "the call is given again");
    let refused = h.refused(|driver, now| {
        driver
            .act_batch(now, (keeper, call), "again", acts, &Default::default(), |_| {
                String::new()
            })
            .map(drop)
    });
    assert_eq!(refusal(refused), engine::Refused::AlreadyDone(call));
    let added = h.d().works().filter(|kept| kept.head.item >= first).count();
    assert_eq!(added, 1, "the batch's item is added once");
    h.on(
        keeper,
        Event::Done {
            halt: call,
            result: format!("{made}\nPR12 is closed."),
        },
    );
    assert_eq!(waiting(&h), Vec::new(), "a batch whose call has its result waits");
}

// A pull request that is the own pull request of a work of the project that has not ended is the engine's to close as
// the work ends, and so is one an item not ended continues: closing either is refused, and so is a second close of one
// pull request in a batch. Nothing waits for the host then.
#[test]
fn close_pull_is_refused_for_a_works_own_pull_request_and_for_one_closed_twice() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, work) = under(&mut h, "Greet the user", root);
    h.on(
        work,
        Event::Pulled {
            number: 7,
            url: "https://host.example/pull/7".to_string(),
        },
    );
    let call = asks(&mut h, keeper);
    let closing = |pull: u64| BatchAct::ClosePull {
        pull,
        said: "Closed.".to_string(),
    };
    let acts = vec![closing(7), closing(9), closing(9)];
    let batched = h.act_batch(keeper, call, "Close the old ones.", acts);
    assert_eq!(
        refusals(&batched),
        [
            out(0, OutOfReach::PullOfWork { pull: 7, item: own }),
            (Some(2), BatchRefused::Twice(Twice::Pull(9))),
        ]
    );
    assert!(!batched.closing);
    assert_eq!(h.d().pull_closings().expect("the closes are read"), Vec::new());
}

// A pull request that an item of the project that has not ended continues is that item's work's, which the engine
// closes as the work ends: closing it is refused, naming the item, though no work has opened it as its own. Once a
// change earlier in a batch cancels the item, the pull request is the architect's to close, and the batch waits for the
// host. Fails where what an item continues is not looked at, or is looked at for an item that has ended.
#[test]
fn close_pull_is_refused_for_a_pull_request_an_item_not_ended_continues() {
    let mut h = H::with(vec![plain(), deliver(), keeper(), splitting(), placing()]);
    let (root, keeper) = root(&mut h);
    // The item stands under one on hold, so that its work begins nothing and the pull request is not yet its own.
    let (parked, _) = under(&mut h, "Wait for the greeting", root);
    h.change(parked, ItemChange::Hold(Some("Not yet.".to_string())));
    let (continuing, _) = h.add(NewItem {
        under: vec![parked],
        continues: Some(store::Continues::Pull(7)),
        ..new_item("Finish the greeting", &[], "placing")
    });
    let closing = BatchAct::ClosePull {
        pull: 7,
        said: "Closed.".to_string(),
    };
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(keeper, call, "Close the old one.", vec![closing.clone()]);
    assert_eq!(
        refusals(&batched),
        [out(
            0,
            OutOfReach::PullOfWork {
                pull: 7,
                item: continuing
            }
        )]
    );
    assert!(!batched.closing);
    assert_eq!(h.d().pull_closings().expect("the closes are read"), Vec::new());
    let call = asks(&mut h, keeper);
    let cancel = BatchAct::Change {
        item: Named::Item(continuing),
        change: Changing::Cancel,
    };
    let batched = h.act_batch(keeper, call, "The greeting is done another way.", vec![cancel, closing]);
    assert!(batched.made() && batched.closing, "{batched:?}");
    let waiting = h.d().pull_closings().expect("the closes are read");
    assert_eq!(waiting.len(), 1, "{waiting:?}");
    assert_eq!(
        waiting[0].closes,
        [PullClose {
            pull: 7,
            said: "Closed.".to_string(),
        }]
    );
}

// A pull request that a later add of the same batch continues is the engine's to close as that item's work ends, as one
// an item not ended continues already is: closing it is refused at the close, whatever the order of the two acts, and
// nothing waits for the host. Fails where a close is judged only against the acts before it, which closed the pull
// request the new item's work starts from.
#[test]
fn close_pull_is_refused_for_a_pull_request_a_later_add_of_the_batch_continues() {
    let mut h = H::with(vec![plain(), deliver(), keeper(), splitting(), placing()]);
    let (root, keeper) = root(&mut h);
    let call = asks(&mut h, keeper);
    let added = next_item(&h);
    let acts = vec![
        BatchAct::ClosePull {
            pull: 12,
            said: "Closed: replaced.".to_string(),
        },
        BatchAct::Add(Adding {
            title: "Finish the greeting".to_string(),
            level: "1".to_string(),
            flow: "placing".to_string(),
            under: vec![Named::Item(root)],
            continues: Some(store::Continues::Pull(12)),
            follow: true,
            ..Adding::default()
        }),
    ];
    let batched = h.act_batch(keeper, call, "The greeting goes on from its pull request.", acts);
    assert_eq!(
        refusals(&batched),
        [out(0, OutOfReach::PullOfWork { pull: 12, item: added })]
    );
    assert!(!batched.closing);
    assert_eq!(h.d().pull_closings().expect("the closes are read"), Vec::new());
}

/// The calls given, of those given.
fn calls_given(todos: &[Todo]) -> Vec<HaltId> {
    (todos.iter())
        .filter_map(|todo| match &todo.effect {
            Effect::Halt { halt, .. } => Some(*halt),
            _ => None,
        })
        .collect()
}

/// Whether the work waits at a cell past its limit of send-backs or of calls.
fn at_a_cell_limit(h: &H, work: WorkNumber) -> bool {
    match h.decision(work) {
        Decision::Wait { on, .. } => on
            .iter()
            .any(|w| matches!(w, Waited::Limit { .. } | Waited::Calls { .. })),
        _ => false,
    }
}

/// An item of the project, under its root, whose work is let on and has asked for a tool and dealt with nothing, run
/// after run, until it waits at its writer's limit of calls.
fn at_the_limit_of_calls(h: &mut H, root: ItemNumber) -> (ItemNumber, WorkNumber) {
    let (own, work) = under(h, "Greet the user", root);
    h.on(work, wrote("request", Outsider::Person, None));
    h.let_on(work);
    for name in ["a", "b", "c", "d", "e"] {
        if at_a_cell_limit(h, work) {
            break;
        }
        let todos = h.returns(work, Came::asks(vec![tool(name)]));
        h.answer(work, calls_given(&todos)[0]);
    }
    assert!(at_a_cell_limit(h, work), "the writer never reached its limit of calls");
    (own, work)
}

/// A writer with questions and a review that can send it back. When it gains open dependencies, an earlier cell runs.
fn limited_flow() -> Compiled {
    let flow = r#"
        name = "limited"
        order = ["prepare", "write", "review"]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let files = [
        ("lines/main.toml", ""),
        ("blocks/preparation.toml", ""),
        ("blocks/text.toml", ""),
        ("blocks/opinions.toml", ""),
        ("blocks/write_questions.toml", QUESTIONS),
        OWNER_MESSAGES,
        START_BLOCK,
        DEPENDENCIES_BLOCK,
        RUNNING_BLOCK,
    ];
    let prepare = r#"
        title = "Prepare"
        kind = "agent"
        line = "main"
        task = "Prepare the greeting."
        when = { deps = "waiting" }
        watches = ["start"]
        outputs = ["preparation"]

        [kinds]
        start = "last_and_latest"
    "#;
    let write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the greeting."
        watches = ["start", "opinions", "write_questions", "main_owner_messages"]
        reads = ["preparation"]
        outputs = ["text", "write_questions"]

        [kinds]
        start = "last_and_latest"
        opinions = "last_and_latest"
        write_questions = "all"
        main_owner_messages = { new_entries = 3 }
        preparation = "latest"
    "#;
    let review = r#"
        title = "Review"
        kind = "agent"
        line = "main"
        task = "Review the greeting."
        watches = ["text"]
        outputs = ["opinions"]

        [kinds]
        text = "last_and_latest"
    "#;
    compiled(
        flow,
        &files,
        &[("prepare", prepare), ("write", write), ("review", review)],
    )
}

/// Lets on a writer, then sends it back twice to its limit.
fn sent_back_to_limit(h: &mut H, root: ItemNumber, questions: Vec<Question>) -> (ItemNumber, WorkNumber) {
    let (item, work) = h.add(NewItem {
        under: vec![root],
        ..new_item("Greet the user", &[], "limited")
    });
    h.let_on(work);
    let mut first = hands_in(&[("text", None)]);
    first.said.questions = questions;
    h.returns(work, first);
    h.hands_in(work, &[("opinions", None)]);
    h.hands_in(work, &[("text", None)]);
    h.hands_in(work, &[("opinions", None)]);
    assert_eq!(
        h.decision(work),
        Decision::Wait {
            at: "write".into(),
            on: vec![Waited::Limit {
                runs: 2,
                by: "review".into()
            }],
        }
    );
    (item, work)
}

// Only an answer that changes meaning takes the writer past its send-back limit. An answer that confirms the
// recommendation and a refused repeat are both earlier in the batch. None of the answers is kept.
#[test]
fn the_answer_that_removed_the_limit_is_named_in_the_go_on_refusal() {
    let mut h = H::with(vec![plain(), keeper(), limited_flow()]);
    let (root, keeper) = root(&mut h);
    let questions = ["first", "second"]
        .into_iter()
        .map(|name| {
            let mut question = asked(name);
            if let Question::Asked { waits, .. } = &mut question {
                *waits = false;
            }
            question
        })
        .collect();
    let (item, work) = sent_back_to_limit(&mut h, root, questions);
    let kept = h.d().work(work).expect("the writer");
    let version = |name| {
        let asked = kept.work.records.latest_asked(name).expect("the question");
        kept.question_version(&asked.cell, asked.at).expect("its version")
    };
    let (first, second) = (version("first"), version("second"));
    let mut acts = answering(item, "first", first, 1);
    acts.extend(answering(item, "first", first, 1));
    acts.extend(answering(item, "second", second, 2));
    acts.push(BatchAct::GoOn {
        item: Named::Item(item),
    });
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let batch = h.act_batch(keeper, call, "Answer the questions.", acts);
    assert_eq!(batch.refused.len(), 2, "{batch:?}");
    assert_eq!(batch.refused[0].at, Some(1), "{batch:?}");
    assert!(h.d().work(work).expect("the writer").work.records.answers.is_empty());
    assert!(at_a_cell_limit(&h, work));
    assert_eq!(
        refusals(&batch)[1],
        out(
            3,
            OutOfReach::LimitRemovedInBatch {
                item,
                cell: "write".into(),
                acts: vec![2],
            },
        )
    );
}

// Adding open dependencies makes the earlier cell apply. The follow writes the updated dependencies. One dependency
// is added and removed again before that write. A refused batch keeps neither the changes nor the follow.
#[test]
fn the_dependency_edits_that_removed_the_limit_are_named_in_the_go_on_refusal() {
    let mut h = H::with(vec![plain(), keeper(), limited_flow()]);
    let (root, keeper) = root(&mut h);
    let (target, work) = sent_back_to_limit(&mut h, root, Vec::new());
    let (first, _) = under(&mut h, "Choose a name", root);
    let (second, _) = under(&mut h, "Choose a greeting", root);
    let (extra, _) = under(&mut h, "Choose an ending", root);
    let change = |change| BatchAct::Change {
        item: Named::Item(target),
        change,
    };
    let depend = |on| change(Changing::DependsOn(Named::Item(on)));
    let acts = vec![
        depend(extra),
        depend(first),
        change(Changing::NoLongerDependsOn(Named::Item(extra))),
        depend(second),
        BatchAct::Follow {
            item: Named::Item(target),
        },
        BatchAct::GoOn {
            item: Named::Item(target),
        },
    ];
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let batch = h.act_batch(keeper, call, "The greeting can go on.", acts);
    assert_eq!(batch.refused.len(), 1, "{batch:?}");
    assert!(item(&h, target).depends_on.is_empty());
    assert!(h.d().work(work).expect("the writer").work.records.follows.is_empty());
    assert!(at_a_cell_limit(&h, work));
    assert_eq!(
        refusals(&batch),
        [out(
            5,
            OutOfReach::LimitRemovedInBatch {
                item: target,
                cell: "write".into(),
                acts: vec![1, 3],
            },
        )]
    );
}

// The first go_on applies the pending dependency write on its trial and loses its limit there. Undoing the
// pending edit means the next go_on can still reach the original limit, since the refused trial was discarded.
#[test]
fn a_go_on_that_applies_the_dependency_write_names_the_earlier_edit() {
    let mut h = H::with(vec![plain(), keeper(), limited_flow()]);
    let (root, keeper) = root(&mut h);
    let (target, work) = sent_back_to_limit(&mut h, root, Vec::new());
    let (needed, _) = under(&mut h, "Choose a name", root);
    let named = Named::Item(target);
    let change = |change| BatchAct::Change { item: named, change };
    let acts = vec![
        change(Changing::DependsOn(Named::Item(needed))),
        BatchAct::GoOn { item: named },
        change(Changing::NoLongerDependsOn(Named::Item(needed))),
        BatchAct::GoOn { item: named },
    ];
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let batch = h.act_batch(keeper, call, "The greeting can go on.", acts);
    assert_eq!(
        refusals(&batch),
        [out(
            1,
            OutOfReach::LimitRemovedInBatch {
                item: target,
                cell: "write".into(),
                acts: vec![0],
            },
        )]
    );
    assert!(at_a_cell_limit(&h, work));
    assert!(item(&h, target).depends_on.is_empty());
}

/// When revised, the greeting is rewritten before the original writer. Each writer has a review and its own limit.
pub(super) fn two_limited_writers() -> Compiled {
    limited_writers(false)
}

/// [`two_limited_writers`], with a last cell that the owner's `closing` alone runs, where `closing` is true. The
/// harness takes a work to end where its last cell first finishes, and so forbids a write of the work's dependencies
/// after the first review; a last cell that never runs lets a batch that is made write them.
fn limited_writers(closing: bool) -> Compiled {
    let last = if closing { r#", "close""# } else { "" };
    let flow = format!(
        r#"
        name = "two_writers"
        order = ["rewrite", "review_rewrite", "write", "review_write"{last}]
        [limits]
        runs = 2
        returns = 2
        calls = 3
        leaves = 3
    "#
    );
    let flow = flow.as_str();
    let writer = |text, opinions, when| {
        format!(
            r#"
            title = "Write"
            kind = "agent"
            line = "main"
            task = "Write the greeting."
            {when}
            watches = ["start", "{opinions}"]
            outputs = ["{text}"]

            [kinds]
            start = "last_and_latest"
            {opinions} = "last_and_latest"
        "#
        )
    };
    let review = |text, opinions| {
        format!(
            r#"
            title = "Review"
            kind = "agent"
            line = "main"
            task = "Review the greeting."
            watches = ["{text}"]
            outputs = ["{opinions}"]

            [kinds]
            {text} = "last_and_latest"
        "#
        )
    };
    let files = [
        ("lines/main.toml", ""),
        ("blocks/text.toml", ""),
        ("blocks/opinions.toml", ""),
        ("blocks/revision.toml", ""),
        ("blocks/revision_opinions.toml", ""),
        ("blocks/revise.toml", "from = \"owner\"\nvalues = [\"yes\", \"no\"]\n"),
        START_BLOCK,
        DEPENDENCIES_BLOCK,
        RUNNING_BLOCK,
    ];
    let mut files = files.to_vec();
    if closing {
        files.push(("blocks/closing.toml", "from = \"owner\"\nvalues = [\"yes\", \"no\"]\n"));
        files.push(("blocks/closed.toml", ""));
    }
    let close = r#"
        title = "Close"
        kind = "agent"
        line = "main"
        task = "Close the greeting."
        watches = ["closing", "closed"]
        outputs = ["closed"]

        [kinds]
        closing = "last_and_latest"
        closed = "latest"
    "#;
    let mut cells = vec![
        (
            "rewrite",
            writer(
                "revision",
                "revision_opinions",
                r#"when = { revise = "yes", deps = "merged" }"#,
            ),
        ),
        ("review_rewrite", review("revision", "revision_opinions")),
        ("write", writer("text", "opinions", "")),
        ("review_write", review("text", "opinions")),
    ];
    if closing {
        cells.push(("close", close.to_string()));
    }
    let cells: Vec<_> = cells.iter().map(|(id, text)| (*id, text.as_str())).collect();
    compiled(flow, &files, &cells)
}

// Adding a dependency skips the rewrite, exposing the older limit. Releasing the older writer in the batch
// must leave the explanation of why the rewrite's limit disappeared.
#[test]
fn a_limit_at_another_cell_keeps_the_reason_the_initial_cell_was_released() {
    let mut h = H::with(vec![plain(), keeper(), two_limited_writers()]);
    let (root, keeper) = root(&mut h);
    let (target, work) = h.add(NewItem {
        under: vec![root],
        ..new_item("Greet the user", &[], "two_writers")
    });
    let send_back_twice = |h: &mut H, text, opinions, writer: &str, review: &str| {
        for _ in 0..2 {
            h.hands_in(work, &[(text, None)]);
            h.hands_in(work, &[(opinions, None)]);
        }
        assert_eq!(
            h.decision(work),
            Decision::Wait {
                at: writer.into(),
                on: vec![Waited::Limit {
                    runs: 2,
                    by: review.into()
                }],
            }
        );
    };
    h.let_on(work);
    send_back_twice(&mut h, "text", "opinions", "write", "review_write");
    h.on(work, wrote("revise", Outsider::Person, Some("yes")));
    send_back_twice(&mut h, "revision", "revision_opinions", "rewrite", "review_rewrite");
    let (needed, _) = under(&mut h, "Choose a name", root);
    let item = Named::Item(target);
    let acts = vec![
        BatchAct::Change {
            item,
            change: Changing::DependsOn(Named::Item(needed)),
        },
        BatchAct::Follow { item },
        BatchAct::GoOn { item },
        BatchAct::GoOn { item },
    ];
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let batch = h.act_batch(keeper, call, "The greeting can go on.", acts);
    assert_eq!(
        refusals(&batch),
        [out(
            3,
            OutOfReach::LimitRemovedInBatch {
                item: target,
                cell: "rewrite".into(),
                acts: vec![0],
            },
        )]
    );
}

/// Holds the work at the limit of the writer, which two open dependencies expose by skipping the rewrite: the work
/// waited at the limit of the rewrite, and a first batch, made and kept, gave it the dependencies and wrote them.
fn at_the_writers_limit_with_two_open_dependencies(
    h: &mut H,
    root: ItemNumber,
    keeper: WorkNumber,
) -> (ItemNumber, WorkNumber, [ItemNumber; 2]) {
    let (target, work) = h.add(NewItem {
        under: vec![root],
        ..new_item("Greet the user", &[], "two_writers")
    });
    let send_back_twice = |h: &mut H, text, opinions| {
        for _ in 0..2 {
            h.hands_in(work, &[(text, None)]);
            h.hands_in(work, &[(opinions, None)]);
        }
    };
    h.let_on(work);
    send_back_twice(h, "text", "opinions");
    h.on(work, wrote("revise", Outsider::Person, Some("yes")));
    send_back_twice(h, "revision", "revision_opinions");
    // The dependencies stand under an item of their own, so that the batch leaves the main dependency of each where it
    // is.
    let (parent, _) = under(h, "Choose the words", root);
    let (first, _) = under(h, "Choose a name", parent);
    let (second, _) = under(h, "Choose a greeting", parent);
    let named = Named::Item(target);
    let acts = vec![
        BatchAct::Change {
            item: named,
            change: Changing::DependsOn(Named::Item(first)),
        },
        BatchAct::Change {
            item: named,
            change: Changing::DependsOn(Named::Item(second)),
        },
        BatchAct::Follow { item: named },
    ];
    let call = asks(h, keeper);
    let batch = h.act_batch(keeper, call, "The greeting waits for two names.", acts);
    assert!(batch.made(), "{batch:?}");
    assert_eq!(item(h, target).depends_on, [first, second]);
    assert_eq!(
        h.decision(work),
        Decision::Wait {
            at: "write".into(),
            on: vec![Waited::Limit {
                runs: 2,
                by: "review_write".into()
            }],
        }
    );
    (target, work, [first, second])
}

// Two open dependencies are taken away one after the other, each followed by the write of the dependencies. The first
// write leaves one waited for, so the writer's limit stands; the second ends it, and the work waits at the rewrite's.
// After that limit is let go, the refusal names only the act of the second removal: the first removed nothing of the
// wait, and neither follow nor the go_on that lets the rewrite go on did.
#[test]
fn only_the_dependency_write_that_ends_the_limit_names_its_acts() {
    let mut h = H::with(vec![plain(), keeper(), limited_writers(true)]);
    let (root, keeper) = root(&mut h);
    let (target, work, [first, second]) = at_the_writers_limit_with_two_open_dependencies(&mut h, root, keeper);
    let named = Named::Item(target);
    let acts = vec![
        BatchAct::Change {
            item: named,
            change: Changing::NoLongerDependsOn(Named::Item(first)),
        },
        BatchAct::Follow { item: named },
        BatchAct::Change {
            item: named,
            change: Changing::NoLongerDependsOn(Named::Item(second)),
        },
        BatchAct::Follow { item: named },
        BatchAct::GoOn { item: named },
        BatchAct::GoOn { item: named },
    ];
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let batch = h.act_batch(keeper, call, "The greeting can go on.", acts);
    assert_eq!(
        refusals(&batch),
        [out(
            5,
            OutOfReach::LimitRemovedInBatch {
                item: target,
                cell: "write".into(),
                acts: vec![2],
            },
        )]
    );
    assert!(at_a_cell_limit(&h, work));
    assert_eq!(item(&h, target).depends_on, [first, second]);
}

// The same, where the go_on itself applies the second removal's write, with no follow before it: the first write
// applied the first removal, so the trial's write has only the second to name.
#[test]
fn a_go_on_that_writes_the_last_dependency_removal_names_only_that_removal() {
    let mut h = H::with(vec![plain(), keeper(), limited_writers(true)]);
    let (root, keeper) = root(&mut h);
    let (target, work, [first, second]) = at_the_writers_limit_with_two_open_dependencies(&mut h, root, keeper);
    let named = Named::Item(target);
    let acts = vec![
        BatchAct::Change {
            item: named,
            change: Changing::NoLongerDependsOn(Named::Item(first)),
        },
        BatchAct::Follow { item: named },
        BatchAct::Change {
            item: named,
            change: Changing::NoLongerDependsOn(Named::Item(second)),
        },
        BatchAct::GoOn { item: named },
    ];
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let batch = h.act_batch(keeper, call, "The greeting can go on.", acts);
    assert_eq!(
        refusals(&batch),
        [out(
            3,
            OutOfReach::LimitRemovedInBatch {
                item: target,
                cell: "write".into(),
                acts: vec![2],
            },
        )]
    );
    assert!(at_a_cell_limit(&h, work));
    assert_eq!(item(&h, target).depends_on, [first, second]);
}

// With the owner's switch on, a work the engine paused, as it does a work a round of which failed, is let on by the
// architect for the batch's reason, and the work keeps that the architect of the project did it. Fails where the
// letting on is refused whatever the switch says, keeps no reason, or is kept as the owner's.
#[test]
fn with_the_switch_on_resume_lets_on_a_work_the_engine_paused_for_the_batchs_reason_as_the_architects() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, work) = under(&mut h, "Greet the user", root);
    let call = asks(&mut h, keeper);
    h.on(work, engine_pause("A round of it failed."));
    h.set_architect_answers(true);
    let why = "The round failed in passing, and it lost nothing.";
    let batched = h.act_batch(keeper, call, why, vec![BatchAct::Resume { item: Named::Item(own) }]);
    assert!(batched.made(), "{batched:?}");
    let kept = h.d().work(work).expect("the work");
    assert!(!decide::paused(&kept.work.records), "the work is still paused");
    let letting = kept.work.records.pauses.iter().last().expect("the letting on");
    let acted = kept.work.acted_for(letting.at).expect("who let it on");
    assert_eq!(acted.why.as_deref(), Some(why));
    assert!(
        matches!(&acted.by, Actor::Architect { work: by, .. } if *by == keeper.0),
        "{acted:?}"
    );
}

// With the switch on, `go_on` lets a work that waits at the limit of a cell go on, for the batch's reason, as the
// architect: the cell is let go on, and the work keeps who did it and why. Fails where the act is refused, lets nothing
// go on, or keeps it as another's or with no reason.
#[test]
fn with_the_switch_on_go_on_lets_a_cell_at_its_limit_go_on_as_the_architect() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, work) = at_the_limit_of_calls(&mut h, root);
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let why = "Its last round dealt with the tool it asked for, and the rest is small.";
    let batched = h.act_batch(keeper, call, why, vec![BatchAct::GoOn { item: Named::Item(own) }]);
    assert!(batched.made(), "{batched:?}");
    assert!(!at_a_cell_limit(&h, work), "the cell still waits at its limit");
    let kept = h.d().work(work).expect("the work");
    assert_eq!(kept.work.records.let_go.len(), 1);
    let at = kept.work.records.let_go.iter().next().expect("the letting go").at;
    let acted = kept.work.acted_for(at).expect("who let it go on");
    assert_eq!(acted.why.as_deref(), Some(why));
    assert!(
        matches!(&acted.by, Actor::Architect { work: by, .. } if *by == keeper.0),
        "{acted:?}"
    );
}

// With the switch on, `go_on` gives a run that rests at its limit of returns the result that lets it go on, as the
// architect and for the batch's reason. Fails where the act is refused, the call gets another result or none, or it is
// kept as another's or with no reason.
#[test]
fn with_the_switch_on_go_on_gives_a_run_at_its_limit_the_result_that_lets_it_go_on() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, work) = under(&mut h, "Greet the user", root);
    h.on(work, wrote("request", Outsider::Person, None));
    h.let_on(work);
    let limit = h.at_limit(work);
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let why = "Each return was sent back for another reason, and the last one is close.";
    let batched = h.act_batch(keeper, call, why, vec![BatchAct::GoOn { item: Named::Item(own) }]);
    assert!(batched.made(), "{batched:?}");
    let kept = h.d().work(work).expect("the work");
    assert_eq!(
        kept.work
            .results
            .get(&limit)
            .map(|r| r.read().expect("the text is held").to_string()),
        Some(engine::GO_ON.to_string()),
        "the call at the limit has the result that lets it go on"
    );
    let done = (kept.work.records.done.iter().find(|done| done.halt == limit)).expect("the call at the limit is done");
    let acted = kept.work.acted_for(done.at).expect("who gave the result");
    assert_eq!(acted.why.as_deref(), Some(why));
    assert!(
        matches!(&acted.by, Actor::Architect { work: by, .. } if *by == keeper.0),
        "{acted:?}"
    );
}

// With the switch on, a work the engine paused for a fault of the engine is let on and paused again in one batch, the
// pause waiting for the overseer's answer: the work then waits on nothing of the owner's, where before the batch it
// waited on the owner for the engine's pause. Fails where the work still waits on the owner after the batch, or the
// batch is refused.
#[test]
fn with_the_switch_on_a_let_on_and_a_hold_in_one_batch_take_the_engines_pause_off_what_waits_on_the_owner() {
    let mut h = harness();
    // The engine's pause is made by hand, apart from a restart's batch, which is no one work's wait on the owner.
    h.checking = false;
    let (root, keeper) = root(&mut h);
    let (own, work) = under(&mut h, "Greet the user", root);
    h.let_on(work);
    // The work's round has ended, asking for a tool: a round under way goes on under a pause and waits on the owner for
    // none, so the engine's pause comes after it, as a failed round's does.
    h.returns(work, Came::asks(vec![tool("ci")]));
    let call = asks(&mut h, keeper);
    h.on(
        work,
        Event::Paused {
            by: Pauser::Engine,
            why: Some("A round failed.".to_string()),
            waits_for: Vec::new(),
            batch: None,
        },
    );
    h.checking = true;
    h.set_architect_answers(true);
    let waits = |h: &H| {
        let at_once = h.d().at_once();
        let view = h.d().view(work).expect("the work is shown");
        let held = h.d().held(work);
        h.d().waits_on_owner_at(work, &view, held, &at_once)
    };
    assert_eq!(waits(&h).len(), 1, "the engine's pause waits on the owner");
    let acts = vec![
        BatchAct::Resume { item: Named::Item(own) },
        BatchAct::Change {
            item: Named::Item(own),
            change: Changing::Hold(Some("Wait for the overseer to mend the engine.".to_string())),
        },
    ];
    let batched = h.act_batch(keeper, call, "The engine failed the round.", acts);
    assert!(batched.made(), "{batched:?}");
    assert!(on_hold(&h, own));
    assert_eq!(waits(&h), []);
}

// `go_on` and `resume` answer no question and write no block: with the switch on, a work that waits only for the
// owner's answer is refused `go_on` as one at no limit and `resume` as one not paused, and the question stays
// unanswered with nothing made of the work's records. Fails where either act makes an event of such a work, or the
// refusal is another.
#[test]
fn go_on_and_resume_leave_a_work_that_waits_only_for_an_answer_as_it_is() {
    let mut h = harness();
    let (planned, work, keeper, _, _) = asking(&mut h);
    h.set_architect_answers(true);
    let kept = |h: &H| {
        let records = &h.d().work(work).expect("the work").work.records;
        (
            records.answers.len(),
            records.let_go.len(),
            records.done.len(),
            records.finished.len(),
            records.pauses.len(),
        )
    };
    let before = kept(&h);
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(
        keeper,
        call,
        "It waits for the owner.",
        vec![BatchAct::GoOn {
            item: Named::Item(planned),
        }],
    );
    assert_eq!(refusals(&batched), [out(0, OutOfReach::NotAtLimit(planned))]);
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(
        keeper,
        call,
        "It waits for the owner.",
        vec![BatchAct::Resume {
            item: Named::Item(planned),
        }],
    );
    assert_eq!(batched.refused.len(), 1, "{batched:?}");
    assert_eq!(kept(&h), before, "the work's records are as they were");
}

// A cell that names a question as waited for holds its work there, whether or not the question waits by itself, and the
// owner is shown it as a wait on them (decision a-question-says-whether-its-cell-waits).
#[test]
fn a_question_a_return_names_as_waited_for_is_a_wait_on_the_owner() {
    let mut h = harness();
    let (root, _) = root(&mut h);
    let (_, work) = h.add(NewItem {
        under: vec![root],
        ..new_item("Plan the greeting", &[], "splitting")
    });
    h.let_on(work);
    let mut other = asked("other");
    if let Question::Asked { waits, .. } = &mut other {
        *waits = false;
    }
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![other];
    // It deals with nothing that ran it, which it leaves for after the answer.
    came.dealt_with = Some(Vec::new());
    came.said.waits_for_questions = Some(vec!["other".into()]);
    let todos = h.returns(work, came);
    assert!(!todos.iter().any(|todo| matches!(todo.effect, Effect::Round { .. })));
    let keys: Vec<String> = owner_waits(&h, work).into_iter().map(|wait| wait.key).collect();
    assert_eq!(keys, ["answer-other"]);
}

// With the switch off the owner alone lets a work go on past its limit, and with it on `go_on` of a work that waits at
// none is refused: here a work at the limit of its calls, and one the owner has not let on. Fails where either is let
// go on, or refused for another reason.
#[test]
fn go_on_is_refused_with_the_switch_off_and_where_the_work_waits_at_no_limit() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (limited, _) = at_the_limit_of_calls(&mut h, root);
    let (idle, _) = under(&mut h, "Say goodbye", root);
    let going = |item| {
        vec![BatchAct::GoOn {
            item: Named::Item(item),
        }]
    };
    let first = asks(&mut h, keeper);
    let batched = h.act_batch(keeper, first, "Go on.", going(limited));
    assert_eq!(refusals(&batched), [out(0, OutOfReach::GoOnOff(limited))]);
    h.set_architect_answers(true);
    let second = asks(&mut h, keeper);
    let batched = h.act_batch(keeper, second, "Go on.", going(idle));
    assert_eq!(refusals(&batched), [out(0, OutOfReach::NotAtLimit(idle))]);
}

// With the switch on, `resume` of a work that is paused and waits at the limit of a cell lifts the pause and leaves the
// limit as it was: each act has one meaning. Fails where the limit goes with the pause.
#[test]
fn resume_lifts_the_engines_pause_and_leaves_a_limit_the_work_waits_at() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, work) = at_the_limit_of_calls(&mut h, root);
    h.on(
        work,
        Event::Paused {
            by: Pauser::Engine,
            why: Some("A round failed.".to_string()),
            waits_for: Vec::new(),
            batch: None,
        },
    );
    h.set_architect_answers(true);
    let call = asks(&mut h, keeper);
    let batched = h.act_batch(
        keeper,
        call,
        "The failure was passing.",
        vec![BatchAct::Resume { item: Named::Item(own) }],
    );
    assert!(batched.made(), "{batched:?}");
    let kept = h.d().work(work).expect("the work");
    assert!(!decide::paused(&kept.work.records), "the pause stands");
    assert!(kept.work.records.let_go.is_empty(), "the cell was let go on");
    assert!(at_a_cell_limit(&h, work), "the limit went with the pause");
}

/// What the work waits on the owner for, as the page counts it.
fn owner_waits(h: &H, work: WorkNumber) -> Vec<driver::owner::Waiting> {
    let at_once = h.d().at_once();
    let view = h.d().view(work).expect("the work is shown");
    let held = h.d().held(work);
    h.d().waits_on_owner_at(work, &view, held, &at_once)
}

// With the switch on, a work at the limit of a cell that is not paused is let go on and paused in one batch: the
// limit is lifted, the pause holds the work, and it waits on nothing of the owner. Fails where the batch is refused, the
// limit stands, or the work is not paused.
#[test]
fn go_on_and_a_hold_in_one_batch_take_a_limit_off_what_waits_on_the_owner() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, work) = at_the_limit_of_calls(&mut h, root);
    h.set_architect_answers(true);
    assert_eq!(owner_waits(&h, work).len(), 1, "the limit waits on the owner");
    let call = asks(&mut h, keeper);
    let acts = vec![
        BatchAct::GoOn { item: Named::Item(own) },
        BatchAct::Change {
            item: Named::Item(own),
            change: Changing::Hold(Some("Wait for the overseer to mend the engine.".to_string())),
        },
    ];
    let batched = h.act_batch(keeper, call, "The engine failed.", acts);
    assert!(batched.made(), "{batched:?}");
    let records = &h.d().work(work).expect("the work").work.records;
    assert!(on_hold(&h, own), "the item is on hold");
    assert!(!records.let_go.is_empty(), "the cell was let go on");
    assert_eq!(owner_waits(&h, work), []);
}

// With the switch on, a work that the engine paused and that waits at the limit of a cell takes one batch of `resume`,
// `go_on` and `hold`: each of the first two lifts what holds the work, and the architect's hold is all that is left.
// Fails where the batch is refused, either stands, or the work waits on the owner afterwards.
#[test]
fn resume_go_on_and_a_hold_in_one_batch_take_the_pause_and_the_limit_off_what_waits_on_the_owner() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, work) = at_the_limit_of_calls(&mut h, root);
    h.on(
        work,
        Event::Paused {
            by: Pauser::Engine,
            why: Some("A round failed.".to_string()),
            waits_for: Vec::new(),
            batch: None,
        },
    );
    h.set_architect_answers(true);
    assert_eq!(
        owner_waits(&h, work).len(),
        2,
        "the pause and the limit wait on the owner"
    );
    let call = asks(&mut h, keeper);
    let acts = vec![
        BatchAct::Resume { item: Named::Item(own) },
        BatchAct::GoOn { item: Named::Item(own) },
        BatchAct::Change {
            item: Named::Item(own),
            change: Changing::Hold(Some("Wait for the overseer to mend the engine.".to_string())),
        },
    ];
    let batched = h.act_batch(keeper, call, "The engine failed.", acts);
    assert!(batched.made(), "{batched:?}");
    let records = &h.d().work(work).expect("the work").work.records;
    assert!(on_hold(&h, own), "the architect's hold stands");
    assert!(!records.let_go.is_empty(), "the cell was let go on");
    assert_eq!(owner_waits(&h, work), []);
}

#[test]
fn an_architect_can_link_a_repair_only_to_a_current_failure_of_its_project() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let (own, _) = under(&mut h, "Repair the nightly check", root);
    let _ = root_of_two(&mut h);
    let calls = asks_many(&mut h, keeper, 4);
    let workflow = "nightly.yml";
    for project in [PROJECT, "two"] {
        h.dm().declare_nightly(project, &[workflow.to_string()]);
    }
    let read = |h: &mut H, project: &str, id, state| {
        let at = h.now();
        h.dm()
            .keep_nightly(store::NightlyRead {
                project: project.to_string(),
                workflow: workflow.to_string(),
                read_at: at,
                state,
                run: Some(store::NightlyRun {
                    id,
                    url: format!("https://example.test/actions/runs/{id}"),
                    commit: "same-head".to_string(),
                    at,
                }),
                why: None,
                held: false,
                found: None,
            })
            .expect("keep the nightly verdict");
    };
    use store::NightlyState::{Failed, Passed};
    read(&mut h, PROJECT, 1, Failed);
    read(&mut h, "two", 1, Failed);
    let current = |h: &H, project| {
        h.d()
            .main_failure_ids(project)
            .into_iter()
            .next()
            .expect("the main failure")
    };
    let foreign = current(&h, "two");
    let failure = current(&h, PROJECT);
    let change = |failure: Option<String>| {
        vec![BatchAct::Change {
            item: Named::Item(own),
            change: Changing::RepairsMain(failure),
        }]
    };
    let refused = h.act_batch(keeper, calls[0], "Fix this check.", change(Some(foreign)));
    assert_eq!(refusals(&refused), [out(0, OutOfReach::MainFailureNotCurrent)]);

    let linked = h.act_batch(keeper, calls[1], "Fix this check.", change(Some(failure.clone())));
    assert!(linked.made(), "{linked:?}");
    let repair = item(&h, own);
    assert_eq!(repair.repairs_main.as_deref(), Some(failure.as_str()));
    let kept = repair.changes().last().expect("the attributed repair link");
    assert_eq!(kept.what, ItemChange::RepairsMain(Some(failure.clone())));
    assert_eq!(
        kept.by,
        Some(Actor::Architect {
            project: PROJECT.to_string(),
            work: keeper.0,
            run: run_of(&h, keeper, calls[1]),
            call: calls[1],
        })
    );

    read(&mut h, PROJECT, 2, Passed);
    read(&mut h, PROJECT, 3, Failed);
    assert_ne!(current(&h, PROJECT), failure);
    let refused = h.act_batch(keeper, calls[2], "Use the old reading.", change(Some(failure)));
    assert_eq!(refusals(&refused), [out(0, OutOfReach::MainFailureNotCurrent)]);
    let cleared = h.act_batch(keeper, calls[3], "Drop the repair link.", change(None));
    assert!(cleared.made(), "{cleared:?}");
    assert_eq!(item(&h, own).repairs_main, None);
}

/// Whether the item is on hold, by its own hold or by the holds of the items that depend on it.
fn on_hold(h: &H, item: ItemNumber) -> bool {
    matches!(h.d().standing_of(item), Some(store::standing::ItemStanding::OnHold(_)))
}

/// The writer at its limit of calls, a message of the architect's, at its exchange's limit, come since: the run its
/// last result would begin pays for the message, so the calls are all the work waits for.
fn calls_limit_with_a_message() -> (H, WorkNumber, ItemNumber, WorkNumber) {
    let mut h = H::with(vec![keeper(), super::starting::speaking(true)]);
    // The calls that bring the work to the limit are of a kind other tests check after each; here what follows them is
    // checked after each, and the harness checks all the store holds as the test ends.
    h.checking = false;
    let (top, keeper) = root(&mut h);
    let (item, work) = h.add_let_on(NewItem {
        under: vec![top],
        writes: vec![first_write("request", None)],
        ..new_item("Check the greeting", &[], "spoken")
    });
    h.set_architect_answers(true);
    send(&mut h, keeper, item, 1);
    h.returns(work, Came::works(vec!["request".into()], vec![handed("text", None)]));
    send(&mut h, keeper, item, 2);
    let read = || Came::works(vec!["main_agent_messages".into()], Vec::new());
    h.returns(work, read());
    h.on(work, wrote("request", Outsider::Person, None));
    h.returns(work, read());
    for name in ["a", "b", "c"] {
        let todos = h.returns(work, Came::asks(vec![tool(name)]));
        h.answer(work, calls_given(&todos)[0]);
    }
    assert!(at_a_cell_limit(&h, work));
    send(&mut h, keeper, item, 3);
    let Decision::Wait { on, .. } = h.decision(work) else {
        panic!("the limit of calls must stand")
    };
    assert!(matches!(on.as_slice(), [Waited::Calls { .. }]), "{on:?}");
    h.checking = true;
    (h, keeper, item, work)
}

fn send(h: &mut H, keeper: WorkNumber, item: ItemNumber, n: u32) {
    let call = asks(h, keeper);
    let batch = h.act_batch(
        keeper,
        call,
        "Ask for a check.",
        vec![BatchAct::Talk {
            to: work::talk::Who::Line("main".into()),
            item: Named::Item(item),
            after: 0,
            text: format!("Check {n}."),
            wait: None,
        }],
    );
    assert!(batch.made(), "{batch:?}");
}

#[test]
fn a_message_rechecks_the_read_position_and_a_line_that_was_available() {
    let mut h = H::with(vec![keeper(), super::starting::speaking(true)]);
    // The assertions inspect each batch; compare the stored history once after the sequence.
    h.checking = false;
    let (top, keeper) = root(&mut h);
    let (item, work) = h.add_let_on(NewItem {
        under: vec![top],
        writes: vec![first_write("request", None)],
        ..new_item("Check the greeting", &[], "spoken")
    });
    let line = work::talk::Who::Line("main".into());
    let roles = |h: &H| driver::conversation::recipients(h.d().work(work).unwrap(), &work::talk::Who::Architect);
    assert!(roles(&h).contains(&line));
    let tell = |h: &mut H, after| {
        let call = asks(h, keeper);
        h.act_batch(
            keeper,
            call,
            "Check the greeting.",
            vec![BatchAct::Talk {
                item: Named::Item(item),
                to: line.clone(),
                after,
                text: "Check it.".into(),
                wait: None,
            }],
        )
    };
    assert!(!tell(&mut h, 1).made(), "no message 1 has been read or written");
    assert!(tell(&mut h, 0).made());
    assert!(
        tell(&mut h, 0).made(),
        "a newer message does not invalidate a previously read position"
    );
    assert_eq!(work::talk::latest(h.d().work(work).unwrap().work), 2);
    h.on(work, Event::Cancelled { why: None });
    assert!(!roles(&h).contains(&line));
    assert!(!tell(&mut h, 0).made(), "the line no longer accepts messages");
    assert_eq!(work::talk::latest(h.d().work(work).unwrap().work), 2);
    h.checking = true;
    h.check();
}

// The architect's message that asks for nothing is made as one: it begins no round of the line it is told to, and is
// written where the line reads it and no cell watches. Fails where the act is carried out as an ordinary message.
#[test]
fn an_architects_message_that_asks_for_nothing_begins_no_round_of_its_line() {
    let mut h = H::with(vec![keeper(), super::starting::speaking(true)]);
    let (top, keeper) = root(&mut h);
    let (item, work) = h.add_let_on(NewItem {
        under: vec![top],
        writes: vec![first_write("request", None)],
        ..new_item("Check the greeting", &[], "spoken")
    });
    h.returns(work, Came::works(vec!["request".into()], vec![handed("text", None)]));
    let began = |h: &H| h.d().work(work).expect("the work").work.records.rounds.len();
    let before = began(&h);
    let call = asks(&mut h, keeper);
    let told = BatchAct::Fyi {
        item: Named::Item(item),
        to: work::talk::Who::Line("main".into()),
        after: 0,
        text: "The release moved.".to_string(),
    };
    let batched = h.act_batch(keeper, call, "The line should know.", vec![told]);
    assert!(batched.made(), "{batched:?}");
    assert_eq!(began(&h), before, "a round began");
    let records = &h.d().work(work).expect("the work").work.records;
    let written: Vec<&str> = (records.written.iter())
        .map(|w| w.block.as_str())
        .filter(|b| b.ends_with("_messages"))
        .collect();
    assert_eq!(written, ["main_fyi_messages"]);
}

#[test]
fn letting_the_writer_past_its_calls_cannot_let_the_architect_send_it_past_its_messages_limit() {
    use driver::owner::Ends;
    let (mut h, keeper, item, work) = calls_limit_with_a_message();
    // No exchange stands to be released, so a release cannot stand in for the leave past the calls.
    let wait = decide::ExchangeWait {
        pair: decide::Exchange {
            sender: "architect".into(),
            recipient: "main".into(),
        },
        version: last_written(&h, work),
    };
    let now = h.now();
    let owner = work::Acted::by(Actor::Owner);
    h.dm()
        .happened_by(now, work, Some(&owner), Event::ReleaseExchange { wait })
        .expect_err("no exchange is waited for");
    assert!(at_a_cell_limit(&h, work));
    let go_on = |h: &mut H, why| {
        let call = asks(h, keeper);
        h.act_batch(
            keeper,
            call,
            why,
            vec![BatchAct::GoOn {
                item: Named::Item(item),
            }],
        )
    };
    let batch = go_on(&mut h, "Allow the last result.");
    assert!(batch.made(), "{batch:?}");
    let kept = h.d().work(work).unwrap();
    assert_eq!(kept.work.records.let_go.len(), 1);
    let run = kept.work.records.started_of(h.round(work).0).unwrap();
    assert!(run.basis[&BlockId::from("main_agent_messages")].is_some());
    let dealt = vec!["request".into(), "main_agent_messages".into()];
    h.returns(work, Came::works(dealt, vec![handed("text", None)]));
    for n in [4, 5] {
        send(&mut h, keeper, item, n);
        h.returns(work, Came::works(vec!["main_agent_messages".into()], Vec::new()));
    }
    send(&mut h, keeper, item, 6);
    let batch = go_on(&mut h, "Try again.");
    assert!(!batch.made(), "{batch:?}");
    let view = h.d().view(work).unwrap();
    let waits = h.d().waits_on_owner_at(work, &view, None, &h.d().at_once());
    let [exchange] = waits.as_slice() else {
        panic!("the exchange alone waits: {waits:?}")
    };
    let Ends::ReleaseExchange { wait } = &exchange.ends else {
        panic!("{waits:?}")
    };
    for word in ["architect", "main", "owner or overseer", &wait.version.0.to_string()] {
        assert!(exchange.why.contains(word), "{}", exchange.why);
    }
    let kept = h.d().work(work).unwrap();
    assert!(h.d().architect_for_wait(kept, &exchange.ends).is_none());
    h.on_by(work, Event::ReleaseExchange { wait: wait.clone() }, &Actor::Owner);
    h.restart();
    assert_eq!(h.round(work).1, "write");
}

/// How many moves in an order the item's changes hold.
fn moves_of(h: &H, number: ItemNumber) -> usize {
    (item(h, number).changes().iter())
        .filter(|change| matches!(change.what, ItemChange::Order { .. }))
        .count()
}

// A batch puts the layer of an item in order: what the item depends on that has not ended, each named once, an item of
// another project among them, and an item added earlier in the batch named by its place. It is judged against the items
// as the acts before it leave them, and leaves the items in the order asked by the moves that need making. An order
// that leaves one out is refused with the one it leaves out, and the acts beside it are not made; the layer of an item
// of another project is out of reach; an order the layer stands in already makes no move. Fails where the order is not
// the one asked, an item added by the batch cannot be named, an item of another project cannot be put in the order or is
// not asked for, or a refused order lets another act of its batch be made.
#[test]
fn a_batch_puts_a_layer_in_order_as_the_acts_before_it_leave_the_items_and_refuses_one_that_is_not_the_layers() {
    let mut h = harness();
    let (root, keeper) = root(&mut h);
    let [a, b, c] = ["a", "b", "c"].map(|title| under(&mut h, title, root).0);
    let (other, _) = of_another_project(&mut h, "Say goodbye");
    let added = next_item(&h);
    let call = asks(&mut h, keeper);
    let acts = vec![
        BatchAct::Change {
            item: Named::Item(root),
            change: Changing::DependsOn(Named::Item(other)),
        },
        adding("d", "plain", vec![Named::Item(root)]),
        BatchAct::Change {
            item: Named::Item(root),
            change: Changing::OrderLayer(vec![
                Named::Added(0),
                Named::Item(other),
                Named::Item(c),
                Named::Item(a),
                Named::Item(b),
            ]),
        },
    ];
    let batched = h.act_batch(keeper, call, "Put the root's layer in order.", acts);
    assert!(batched.made(), "{batched:?}");
    assert_eq!(item(&h, root).order, [added, other, c, a, b]);
    // The longest run that stood in the order asked, a and b, did not move.
    assert_eq!(moves_of(&h, root), 3);
    // Each move is kept as the architect's, with the batch's reason.
    let made = item(&h, root);
    let last = made.changes().last().expect("a change");
    assert_eq!(last.why.as_deref(), Some("Put the root's layer in order."));
    assert!(matches!(last.by, Some(Actor::Architect { .. })), "{:?}", last.by);

    // An order that leaves b out is refused naming b, and the title change beside it is not made.
    let call = asks(&mut h, keeper);
    let acts = vec![
        BatchAct::Change {
            item: Named::Item(a),
            change: Changing::Title("Not made".to_string()),
        },
        BatchAct::Change {
            item: Named::Item(root),
            change: Changing::OrderLayer(vec![
                Named::Item(added),
                Named::Item(other),
                Named::Item(c),
                Named::Item(a),
            ]),
        },
    ];
    let batched = h.act_batch(keeper, call, "Leave one out.", acts);
    assert_eq!(
        refusals(&batched),
        [(
            Some(1),
            BatchRefused::Failed(Failed::NotChanged {
                asked: 1,
                refused: vec![driver::NotMade {
                    at: 0,
                    item: root,
                    why: driver::changes::Refused::Unchangeable(driver::Unchangeable::NotTheLayer {
                        missing: vec![b],
                        extra: vec![],
                        twice: vec![],
                    }),
                }],
            })
        )]
    );
    assert_eq!(item(&h, a).title, "a");
    assert_eq!(item(&h, root).order, [added, other, c, a, b]);

    // The layer of an item of another project is out of reach.
    let call = asks(&mut h, keeper);
    let acts = vec![BatchAct::Change {
        item: Named::Item(other),
        change: Changing::OrderLayer(vec![Named::Item(a)]),
    }];
    let batched = h.act_batch(keeper, call, "Reach too far.", acts);
    assert_eq!(refusals(&batched), [out(0, OutOfReach::OtherProject(other))]);

    // A layer that stands in the order asked makes no move.
    let call = asks(&mut h, keeper);
    let acts = vec![BatchAct::Change {
        item: Named::Item(root),
        change: Changing::OrderLayer(vec![
            Named::Item(added),
            Named::Item(other),
            Named::Item(c),
            Named::Item(a),
            Named::Item(b),
        ]),
    }];
    let batched = h.act_batch(keeper, call, "Nothing to move.", acts);
    assert!(batched.made(), "{batched:?}");
    assert_eq!(moves_of(&h, root), 3);
}

/// Who set the hold before the merge that stands on an item.
#[derive(Clone, Copy, Debug)]
enum HeldBy {
    Architect,
    Owner,
    /// The architect set it, and the owner then said too that the item holds.
    ArchitectThenOwner,
    /// The owner set it, and the architect then said too that the item holds.
    OwnerThenArchitect,
    Overseer,
}

/// An item whose hold before its merge stands as `by` says, its work asking the question of this name, made by the asks
/// file the flows use, with the switch on that the architects answer: the harness, the item, its work, the root's work
/// and the version of the question.
fn asks_of_a_held_item(question: &str, by: HeldBy) -> (H, ItemNumber, WorkNumber, WorkNumber, u64) {
    let asks = flow::asks_file();
    let flow = splitting_with(&[(asks.as_str(), include_str!("../../../../../flow/agents/asks.toml"))]);
    let mut h = H::with(vec![plain(), deliver(), keeper(), flow]);
    // Each test checks the store once, at its end.
    h.checking = false;
    let (root, keeper) = root(&mut h);
    let (item, work) = h.add(NewItem {
        under: vec![root],
        ..new_item("Plan the greeting", &[], "splitting")
    });
    h.set_architect_answers(true);
    if matches!(by, HeldBy::OwnerThenArchitect) {
        h.change(item, ItemChange::HoldsBeforeMerge(true));
    }
    if matches!(
        by,
        HeldBy::Architect | HeldBy::ArchitectThenOwner | HeldBy::OwnerThenArchitect
    ) {
        let call = asks_many(&mut h, keeper, 1)[0];
        let hold = BatchAct::Change {
            item: Named::Item(item),
            change: Changing::HoldsBeforeMerge(true),
        };
        let batched = h.act_batch(keeper, call, "Read it before it merges.", vec![hold]);
        assert!(batched.made(), "{batched:?}");
    }
    if matches!(by, HeldBy::Owner | HeldBy::ArchitectThenOwner) {
        h.change(item, ItemChange::HoldsBeforeMerge(true));
    }
    if matches!(by, HeldBy::Overseer) {
        let overseer = work::Actor::Session("overseer".to_string());
        let hold = Asked::Item(ItemChange::HoldsBeforeMerge(true));
        h.changes_by(vec![(item, hold)], "Read it before it merges.", &overseer);
    }
    h.let_on(work);
    let mut came = hands_in(&[("text", None)]);
    came.said.questions = vec![asked(question)];
    h.returns(work, came);
    let version = (super::happened::waits_on_owner(&h, work).into_iter())
        .find_map(|wait| match wait.ends {
            driver::owner::Ends::Answer { version, .. } => version,
            _ => None,
        })
        .expect("the question waits");
    (h, item, work, keeper, version)
}

// The hold is the stop of whoever set it: the architect is named for the question of a hold it set, and its answer is
// taken. Each fails where the question stays the owner's.
fn answers_its_own_hold(question: &str) {
    let (mut h, item, work, keeper, version) = asks_of_a_held_item(question, HeldBy::Architect);
    let waits = super::happened::waits_on_owner(&h, work);
    let kept = h.d().work(work).expect("the work");
    assert_eq!(h.d().architect_for_wait(kept, &waits[0].ends), Some(PROJECT));
    let call = asks(&mut h, keeper);
    let acts = answering(item, question, version, 1);
    let batched = h.act_batch(keeper, call, "The plan was read.", acts);
    assert!(batched.made(), "{batched:?}");
    h.check();
}

#[test]
fn the_architect_answers_before_the_merge_for_a_hold_it_set() {
    answers_its_own_hold("hold_before_merge");
}

#[test]
fn the_architect_answers_before_completing_without_changes_for_a_hold_it_set() {
    answers_its_own_hold("hold_before_completion");
}

// A hold the owner set, or said of again after the architect, is the owner's to lift: the architect is not named for
// its question and its answer is refused. Each fails where the answer is taken.
fn leaves_the_owners_hold(question: &str, by: HeldBy) {
    let (mut h, item, work, keeper, version) = asks_of_a_held_item(question, by);
    let waits = super::happened::waits_on_owner(&h, work);
    let kept = h.d().work(work).expect("the work");
    assert_eq!(h.d().architect_for_wait(kept, &waits[0].ends), None);
    let call = asks(&mut h, keeper);
    let acts = answering(item, question, version, 1);
    let batched = h.act_batch(keeper, call, "The plan was read.", acts);
    let refused = out(0, OutOfReach::OwnersOnly(question.to_string()));
    assert_eq!(refusals(&batched), [refused]);
    h.check();
}

#[test]
fn the_question_before_the_merge_of_a_hold_the_owner_set_is_the_owners() {
    leaves_the_owners_hold("hold_before_merge", HeldBy::Owner);
}

#[test]
fn a_hold_the_owner_said_of_after_the_architect_is_the_owners() {
    leaves_the_owners_hold("hold_before_completion", HeldBy::ArchitectThenOwner);
}

// Saying that the item holds over the owner's hold does not make the hold the architect's: else it could take any hold
// of the owner's for its own and then answer. Fails where the answer is taken.
#[test]
fn a_hold_the_architect_said_of_after_the_owner_stays_the_owners() {
    leaves_the_owners_hold("hold_before_merge", HeldBy::OwnerThenArchitect);
}

// A hold the overseer set is not the architect's either. Fails where the answer is taken.
#[test]
fn the_question_before_the_merge_of_a_hold_the_overseer_set_is_the_owners() {
    leaves_the_owners_hold("hold_before_merge", HeldBy::Overseer);
}

#[test]
fn a_project_notice_replacement_and_withdrawal_are_local_and_atomic() {
    let mut h = H::with(vec![telling_keeper(), plain()]);
    let (our_item, ours) = root(&mut h);
    let theirs = root_of_two(&mut h);
    let call = asks(&mut h, ours);
    let batch = h.act_batch(
        ours,
        call,
        "Conserve CI.",
        vec![BatchAct::PublishNotice("Batch checks.".into())],
    );
    assert!(batch.made(), "{batch:?}");
    let active = Some(store::ProjectNotice {
        revision: 1,
        text: Some("Batch checks.".into()),
    });
    assert_eq!(h.d().project_notice(PROJECT).unwrap(), active);
    assert_eq!(h.d().project_notice("two").unwrap(), None);

    h.let_on(theirs);
    let call = asks(&mut h, theirs);
    let batch = h.act_batch(
        theirs,
        call,
        "Coordinate work in the second project.",
        vec![BatchAct::PublishNotice("Keep the current check running.".into())],
    );
    assert!(batch.made(), "{batch:?}");
    let their_notice = Some(store::ProjectNotice {
        revision: 1,
        text: Some("Keep the current check running.".into()),
    });
    assert_eq!(h.d().project_notice("two").unwrap(), their_notice);
    assert_eq!(h.d().project_notice(PROJECT).unwrap(), active);

    let before = h.d().works().count();
    let call = asks(&mut h, ours);
    let batch = h.act_batch(
        ours,
        call,
        "Change the guidance.",
        vec![
            adding("Review the build", "plain", vec![Named::Item(our_item)]),
            BatchAct::PublishNotice("CI recovered.".into()),
            BatchAct::WithdrawNotice(1),
        ],
    );
    assert_eq!(refusals(&batch), [out(2, OutOfReach::NoticeNotCurrent)]);
    assert_eq!(h.d().works().count(), before, "the refused batch added an item");
    assert_eq!(h.d().project_notice(PROJECT).unwrap(), active);

    let call = asks(&mut h, ours);
    let batch = h.act_batch(
        ours,
        call,
        "End the guidance.",
        vec![
            BatchAct::PublishNotice("CI recovered.".into()),
            BatchAct::WithdrawNotice(2),
        ],
    );
    assert!(batch.made(), "{batch:?}");
    h.restart();
    let duplicate = h.refused(|driver, now| {
        driver
            .act_batch(
                now,
                (ours, call),
                "Replay after restart.",
                vec![BatchAct::PublishNotice("Must not return.".into())],
                &Default::default(),
                |_| String::new(),
            )
            .map(drop)
    });
    assert_eq!(refusal(duplicate), engine::Refused::AlreadyDone(call));
    assert_eq!(
        h.d().project_notice(PROJECT).unwrap(),
        Some(store::ProjectNotice {
            revision: 3,
            text: None
        })
    );
    assert_eq!(h.d().project_notice("two").unwrap(), their_notice);
}
