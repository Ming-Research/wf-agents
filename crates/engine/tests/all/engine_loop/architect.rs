//! The architect's flow as the repository defines it (`flow/architect`), through `handle` only: the work of a project's
//! root item, which learns the project at the start of each session, drafts a new policy when a change is asked for,
//! adopts the draft once the owner answers that the work is to follow it, and keeps the items as each new thing comes.
//! What the engine does for any flow is held by the other tests of its loop; these hold the flow to its design (design
//! document `the-architect-in-the-flow`, "The cells"): what runs each cell, that the policy takes effect only on the
//! owner's answer "follow" about the latest draft while the items are kept by the policy in force until then, that the
//! architect's rounds take no slot of the project, and that the work waits at its last cell for what happens next and
//! never ends by a run.

use std::collections::BTreeSet;
use std::path::Path;

use decide::{Cell, Condition, Decision, TestName};

use super::questions::asked;
use super::*;

/// The architect's flow as the repository defines it, compiled against what the engine has for it.
fn architect() -> Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/architect");
    let source = flow::read(&dir).expect("the architect's flow is read");
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let has = Has {
        sources: names(&[
            "answer",
            "architects",
            "happened",
            "main",
            "session",
            "start",
            "talks",
            "tree",
            "words",
        ]),
        acts: names(&["place", "adopt"]),
        tools: names(&["act", "look", "query", "version"]),
        ..Default::default()
    };
    compile(&source, &has).unwrap_or_else(|faults| {
        panic!(
            "the architect's flow does not compile: {}",
            test_support::short(&faults)
        )
    })
}

/// The cell of this id, as the walk reads it.
fn cell<'f>(flow: &'f Compiled, id: &str) -> &'f Cell {
    let place = (flow.flow.place(&id.into())).unwrap_or_else(|| panic!("the flow has a cell {id}"));
    &flow.flow.cells()[place]
}

/// The data whose new versions run the cell, by their names.
fn runs_on(flow: &Compiled, id: &str) -> BTreeSet<String> {
    (cell(flow, id).runs_on.iter())
        .map(|block| block.as_str().to_string())
        .collect()
}

fn named(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| n.to_string()).collect()
}

/// A write from outside the work, which no person makes: what the engine writes of the project and of the line.
fn outside(block: &str) -> Event {
    wrote(block, Outsider::Outside, true, None)
}

/// A work on the architect's flow that the owner has let on: S1 has made its directory, and L1's first round is under
/// way. The work and L1's run.
fn learning() -> (W, RunId) {
    let mut w = W {
        flow: architect(),
        work: Work::default(),
        clock: START,
    };
    let effects = w.on(outside("start"));
    let (start, cell, ..) = round(&effects);
    assert_eq!(cell, "S1");
    let effects = w.returns(start, hands_in(&[("place", None)]));
    let (learn, cell, ..) = round(&effects);
    assert_eq!(cell, "L1", "the line's first session learns the project first");
    (w, learn)
}

/// What P1 hands in: a draft of the policy, asking the owner in the question `follow`, which it does not wait for and
/// whose first option, "follow", it recommends, whether the work is to follow it.
fn drafts() -> Came {
    let mut came = hands_in(&[("policy_draft", None)]);
    came.said.questions = vec![asked("follow", false)];
    came
}

/// What P1 hands in for the owner's answer to its question where it changes nothing: it deals with the answer, and
/// writes no block.
fn changes_nothing() -> Came {
    Came::works(vec!["p1_questions".into()], Vec::new())
}

/// L1 asks for a policy, and P1 drafts one and asks the owner whether the work is to follow it: the work, which does
/// not wait for the answer, and has nothing new for K1 yet.
fn drafted() -> W {
    let (mut w, learn) = learning();
    let effects = w.returns(learn, hands_in(&[("notes", None), ("policy_change", None)]));
    let (draft, cell, ..) = round(&effects);
    assert_eq!(cell, "P1");
    assert_eq!(w.returns(draft, drafts()), [], "P2 is passed, and K1 has nothing new");
    w
}

/// The owner answers the latest version of P1's question with this option: the effects of the answer.
fn answers(w: &mut W, option: u64) -> Vec<Effect> {
    let version = w.version("follow");
    w.answers("follow", version, option)
}

/// The owner answers "do not follow" to the latest version of P1's question, which runs P1, and P1 hands in what came:
/// the effects of its return.
fn not_followed(w: &mut W, came: Came) -> Vec<Effect> {
    let effects = answers(w, 2);
    let (draft, cell, ..) = round(&effects);
    assert_eq!(cell, "P1", "the answer P1's question does not recommend runs P1");
    w.returns(draft, came)
}

/// A work whose draft the owner said to follow, which P2 adopted, and whose K1 has kept the items for the new policy:
/// it waits at K1 for what happens next.
fn keeping() -> W {
    let mut w = drafted();
    let effects = answers(&mut w, 1);
    let (adopt, cell, ..) = round(&effects);
    assert_eq!(cell, "P2", "the answer \"follow\" runs P2, and P1 not again");
    let effects = w.returns(adopt, hands_in(&[("policy", None)]));
    let (keep, cell, ..) = round(&effects);
    assert_eq!(cell, "K1", "the new policy runs K1");
    assert_eq!(
        w.returns(keep, hands_in(&[("notes", None)])),
        [],
        "the notes run no cell"
    );
    w
}

/// The cells whose runs finished, in the order they finished.
fn finished_cells(w: &W) -> Vec<String> {
    let cell = |run: RunId| {
        (w.work.records.started.iter())
            .find(|s| s.run == run)
            .map(|s| s.cell.to_string())
            .expect("the run started")
    };
    w.work.records.finished.iter().map(|f| cell(f.run)).collect()
}

/// Whether the work waits at this cell, for something it does not make itself.
fn waits_at(w: &W, at: &str) -> bool {
    matches!(w.decision(), Decision::Wait { at: cell, .. } if cell.as_str() == at)
}

// Each cell runs on the data the design says wake it, and on none other: S1 on the owner's first letting the work on;
// L1 on that and on a new session of the line; P1 on a change asked of the policy, on the owner's answer to its
// question and on the owner's words to it; P2 on a new draft, where its condition, the owner's answer "follow" to P1's
// question `follow` about the latest draft, holds; K1 on what happened in the project, the owner's words in a talk,
// another project's architect and a new policy. Fails where a cell watches anything else, or P2 runs on any other
// answer.
#[test]
fn each_cell_runs_only_on_what_the_design_says_wakes_it() {
    let flow = architect();
    assert_eq!(runs_on(&flow, "S1"), named(&["start"]));
    assert_eq!(runs_on(&flow, "L1"), named(&["start", "session"]));
    assert_eq!(
        runs_on(&flow, "P1"),
        named(&["policy_change", "p1_questions", "p1_words"])
    );
    assert_eq!(runs_on(&flow, "P2"), named(&["policy_draft"]));
    assert_eq!(
        runs_on(&flow, "K1"),
        named(&["happened", "talks", "architects", "policy"])
    );
    let followed = TestName::from("followed");
    assert_eq!(cell(&flow, "P2").applies, [Condition::Test(followed.clone())]);
    let answer = (flow.flow.tests()[&followed].answer.as_ref()).expect("the test reads an answer");
    assert_eq!(
        (answer.question.as_str(), answer.cell.as_str(), answer.option),
        ("follow", "P1", 1)
    );
}

// The architect's rounds take no slot of the project, K1's least of all: the slots bound the project's works, which K1
// lets on as a slot comes free. Each of the three is still an agent's cell. Fails where any of them would take a slot.
#[test]
fn the_architects_cells_take_no_slot_of_the_project() {
    let flow = architect();
    for id in ["L1", "P1", "K1"] {
        let cell = cell(&flow, id);
        assert!(cell.agent && !cell.slot, "{id}");
    }
}

// A work let on runs S1, then L1, which asks for a policy; P1 drafts one and asks the owner, and the work does not wait:
// what happens before the answer runs K1, which keeps the items by the policy in force. The owner's answer "follow",
// given while K1's round is under way, runs no cell at once and tells that round nothing; once the round ends, P2
// adopts the draft, then K1 runs for the new policy. The work then waits at K1 for what happens next and has not ended.
// Fails where P1's question holds K1 back, where the answer "follow" runs P1 or cuts into K1's round, or where the work
// ends at any cell.
#[test]
fn a_work_let_on_learns_the_project_adopts_the_draft_the_owner_follows_and_keeps_the_items_without_end() {
    let mut w = drafted();
    assert!(waits_at(&w, "K1"), "{:?}", w.decision());
    let effects = w.on(outside("happened"));
    let (keep, cell, ..) = round(&effects);
    assert_eq!(cell, "K1", "K1 runs while P1's question is not answered");
    assert_eq!(answers(&mut w, 1), [], "the answer \"follow\" waits for K1's round");
    let effects = w.returns(keep, hands_in(&[("notes", None)]));
    let (adopt, cell, ..) = round(&effects);
    assert_eq!(cell, "P2");
    let effects = w.returns(adopt, hands_in(&[("policy", None)]));
    let (keep, cell, ..) = round(&effects);
    assert_eq!(cell, "K1");
    assert_eq!(w.returns(keep, hands_in(&[("notes", None)])), []);
    assert!(waits_at(&w, "K1"), "{:?}", w.decision());
    assert_eq!(finished_cells(&w), ["S1", "L1", "P1", "K1", "P2", "K1"]);
}

// P2 adopts a draft only once the owner has answered "follow" to P1's question about that draft: the answer "do not
// follow" runs P1, which drafts anew and asks again, and P2 does not run until the owner answers "follow" to the
// question about the new draft. Fails where P2 runs on another answer, or on an answer about an earlier draft.
#[test]
fn the_draft_becomes_the_policy_only_once_the_owner_answers_follow_to_the_question_about_it() {
    let mut w = drafted();
    let first = w.version("follow");
    assert_eq!(
        not_followed(&mut w, drafts()),
        [],
        "the new draft waits for its own answer"
    );
    assert_ne!(
        w.version("follow"),
        first,
        "the question is asked anew about the new draft"
    );
    let effects = answers(&mut w, 1);
    let (_, cell, ..) = round(&effects);
    assert_eq!(cell, "P2");
    assert_eq!(finished_cells(&w), ["S1", "L1", "P1", "P1"]);
}

// While the owner has not said to follow the latest draft, P2 holds back nothing: K1 runs for what happens before the
// answer, and once P1, run for the answer "do not follow", hands in nothing, P2 is passed and K1 runs for what happened
// while P1 ran. Fails where P2 adopts the draft or holds K1 back.
#[test]
fn after_do_not_follow_p2_is_passed_and_the_items_are_kept_by_the_policy_in_force() {
    let mut w = drafted();
    let effects = w.on(outside("happened"));
    let (keep, cell, ..) = round(&effects);
    assert_eq!(cell, "K1", "P1's question holds nothing");
    assert_eq!(w.returns(keep, hands_in(&[("notes", None)])), []);
    let effects = answers(&mut w, 2);
    let (draft, cell, ..) = round(&effects);
    assert_eq!(cell, "P1");
    assert_eq!(w.on(outside("happened")), [], "a round is under way");
    let effects = w.returns(draft, changes_nothing());
    let (_, cell, ..) = round(&effects);
    assert_eq!(cell, "K1", "P2 is passed");
}

// In a work that keeps the items: main's head and the design tree run no cell; what happened, the owner's words in a
// talk and another architect's words each run K1; a new session runs L1, and K1 goes on after it with what came while
// L1 ran; and where a new session and something for K1 come together, L1 runs first. Fails where any of them runs
// another cell, or K1 runs before L1 in a new session.
#[test]
fn each_new_thing_runs_the_cell_the_design_says_and_a_new_session_learns_the_project_first() {
    let mut w = keeping();
    for block in ["main", "tree"] {
        assert_eq!(w.on(outside(block)), [], "{block} runs no cell");
    }
    for block in ["happened", "talks", "architects"] {
        let effects = w.on(outside(block));
        let (keep, cell, ..) = round(&effects);
        assert_eq!(cell, "K1", "{block}");
        assert_eq!(w.returns(keep, hands_in(&[("notes", None)])), [], "{block}");
    }
    let effects = w.on(outside("session"));
    let (learn, cell, ..) = round(&effects);
    assert_eq!(cell, "L1");
    assert_eq!(w.on(outside("happened")), [], "a round is under way");
    let effects = w.returns(learn, Came::works(vec!["session".into()], Vec::new()));
    let (keep, cell, ..) = round(&effects);
    assert_eq!(cell, "K1", "K1 goes on after L1");
    assert_eq!(w.on(outside("session")), [], "a round is under way");
    assert_eq!(w.on(outside("talks")), [], "a round is under way");
    let effects = w.returns(keep, hands_in(&[("notes", None)]));
    let (_, cell, ..) = round(&effects);
    assert_eq!(
        cell, "L1",
        "the new session learns the project before K1 takes what came"
    );
}
