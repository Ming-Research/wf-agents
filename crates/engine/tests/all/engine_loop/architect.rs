//! The architect's flow as the repository defines it (`flow/architect`), through `handle` only: the work of a project's
//! root item, which learns the project at the start of each session, drafts a new policy when a change is asked for,
//! adopts the draft once the owner answers that the work is to follow it, and keeps the items as each new thing comes.
//! What the engine does for any flow is held by the other tests of its loop; these hold the flow to its design (design
//! document `the-architect-in-the-flow`, "The cells"): what runs each cell, that the engine asks whether to follow each
//! draft, that the policy takes effect only on the owner's answer "Follow" about the latest draft while the items are
//! kept by the policy in force until then, that the architect's rounds take no slot of the project, that K1 gathers what
//! happened and what other architects say and runs at once on the owner's words, the policy and the switch, and that the
//! work waits at its last cell for what happens next and never ends by a run.

use std::collections::BTreeSet;
use std::num::NonZeroU32;
use std::path::Path;

use decide::{Cell, Condition, Decision, Gathers, TestName, Waited};
use engine::spoken::To;
use engine::{Question, gathered_until};
use flow::GatherWait;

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
            "answering",
            "architects",
            "happened",
            "owner_waits",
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

/// What P1 hands in: a draft of the policy, and no question. The engine asks the owner whether the work is to follow
/// it, as P1's run finishes.
fn drafts() -> Came {
    hands_in(&[("policy_draft", None)])
}

/// What P1 hands in for the owner's answer to its question where it changes nothing: it deals with the answer, and
/// writes no block.
fn changes_nothing() -> Came {
    Came::works(vec!["p1_questions".into()], Vec::new())
}

/// L1 asks for a policy, and P1 drafts one, which the engine asks the owner whether the work is to follow: the work,
/// which does not wait for the answer, and has nothing new for K1 yet.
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

/// The owner answers "Do not follow" to the latest version of the question `follow`, which runs P1, and P1 hands in
/// what came: the effects of its return.
fn not_followed(w: &mut W, came: Came) -> Vec<Effect> {
    let effects = answers(w, 2);
    let (draft, cell, ..) = round(&effects);
    assert_eq!(cell, "P1", "the answer the question does not recommend runs P1");
    w.returns(draft, came)
}

/// The versions of the question `follow`, in the order they were asked.
fn follows(w: &W) -> Vec<&decide::Questioned> {
    (w.work.records.questions.iter())
        .filter(|q| q.name == "follow")
        .collect()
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
        named(&["happened", "owner_waits", "talks", "architects", "policy", "answering"])
    );
    let followed = TestName::from("followed");
    assert_eq!(cell(&flow, "P2").applies, [Condition::Test(followed.clone())]);
    let answer = (flow.flow.tests()[&followed].answer.as_ref()).expect("the test reads an answer");
    assert_eq!(
        (answer.question.as_str(), answer.cell.as_str(), answer.option),
        ("follow", "P1", 1)
    );
}

// A run of K1 is told of at most twenty of the owner waits new to it, the earliest, and the rest run it again. The web
// test of the first switching on of answers takes a smaller bound to fill a run with a few waits, so that the number the
// flow gives is held here. Fails where the flow gives K1 another bound of the owner waits.
#[test]
fn a_run_of_k1_is_told_of_at_most_twenty_owner_waits() {
    let flow = architect();
    let told = &cell(&flow, "K1").told_at_most;
    let bound = |block: &str| told.iter().find(|(b, _)| b.as_str() == block).map(|(_, n)| n.get());
    assert_eq!(bound("owner_waits"), Some(20));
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

// As P1's run that hands in a draft finishes, the engine asks the owner in P1's questions whether the work is to follow
// the draft, in the words of the test of P2's condition: not waited for, recommending "Follow", the option the test
// looks for, with the two options in their order. The question is the engine's, kept beside the records as it was
// asked, and the version of P1's questions it writes says it. Fails where P1's agent has to ask the question itself, or
// where the engine asks it in other words or waits for it.
#[test]
fn the_engine_asks_whether_to_follow_each_draft_in_p1_s_questions_not_waited_for_and_recommending_follow() {
    let w = drafted();
    let asked = follows(&w);
    let [latest] = asked.as_slice() else {
        panic!("the question is asked once: {asked:?}");
    };
    assert_eq!(
        (latest.cell.as_str(), latest.engine, latest.waits, latest.withdrawn),
        ("P1", true, false, false)
    );
    let draft = (w.work.records.finished.iter())
        .rfind(|f| f.writes.iter().any(|w| w.block.as_str() == "policy_draft"))
        .expect("P1 handed in a draft");
    assert!(latest.at > draft.at, "it is asked after the draft it is about");
    let words = &w.flow.question_words[&TestName::from("followed")];
    let Some(Question::Asked {
        waits,
        recommends,
        ask,
        options,
        ..
    }) = w.work.question(latest)
    else {
        panic!("the engine's question is kept: {:?}", w.work.asked_at_finish);
    };
    assert!(!waits);
    assert_eq!(*recommends, Some(1));
    assert_eq!(ask, &words.ask);
    let does: Vec<&str> = options.iter().map(|o| o.does.as_str()).collect();
    assert_eq!(does, ["Follow", "Do not follow"]);
    assert_eq!(w.work.asked_at_finish.get(&latest.at), w.work.question(latest));
    let questions = (w.work.records.written.iter())
        .rfind(|v| v.block.as_str() == "p1_questions")
        .expect("a version of P1's questions");
    let content = &w.work.contents[&(questions.block.clone(), questions.at)];
    assert!(!questions.matters, "the ask is new to no cell");
    assert!(content.contains(words.ask.as_str()), "{content}");
    assert!(content.contains("Recommended: option 1."), "{content}");
}

// A return of P1 that asks the question `follow` itself is sent back: the question is the engine's. Fails where P1's
// agent could ask it anew in other words, or withdraw it.
#[test]
fn a_return_of_p1_that_asks_follow_itself_is_sent_back() {
    let mut w = drafted();
    let (draft, cell, ..) = round(&answers(&mut w, 2));
    assert_eq!(cell, "P1");
    let mut came = drafts();
    came.said.questions = vec![asked("follow", false)];
    let (again, cell, _, given) = round(&w.returns(draft, came));
    assert_eq!((again, cell.as_str()), (draft, "P1"));
    assert_eq!(
        given,
        Given::SentBack(vec![Unmet::QuestionTaken {
            name: "follow".to_string()
        }])
    );
    assert_eq!(follows(&w).len(), 1, "nothing of it was asked");
}

// The owner answers "Do not follow", then "Follow" to the same version, while P1's round for the first answer is under
// way: the second answer changes the option the work goes by and runs P1 again, which, as its words for its questions
// say, hands in nothing, and P2 then adopts the draft. Fails where the second answer leaves the draft unadopted.
#[test]
fn follow_given_after_do_not_follow_to_the_same_draft_runs_p1_which_hands_in_nothing_and_p2_adopts_it() {
    let mut w = drafted();
    let (draft, cell, ..) = round(&answers(&mut w, 2));
    assert_eq!(cell, "P1");
    assert_eq!(answers(&mut w, 1), [], "P1's round is under way");
    let (again, cell, ..) = round(&w.returns(draft, changes_nothing()));
    assert_eq!(cell, "P1", "the answer \"Follow\" after \"Do not follow\" runs P1");
    let (_, cell, ..) = round(&w.returns(again, changes_nothing()));
    assert_eq!(cell, "P2");
    assert_eq!(follows(&w).len(), 1, "the draft was asked about once");
}

// A draft handed in again, even as it was, is a new version, which the engine asks about anew: an answer "Follow" to
// the version before it makes nothing the policy. Fails where an answer about an earlier draft lets P2 adopt a later
// one.
#[test]
fn a_draft_handed_in_again_is_asked_about_anew_and_the_answer_to_follow_the_one_before_adopts_nothing() {
    let mut w = drafted();
    let first = w.version("follow");
    let (draft, ..) = round(&answers(&mut w, 2));
    assert_eq!(answers(&mut w, 1), [], "P1's round is under way");
    let (again, cell, ..) = round(&w.returns(draft, changes_nothing()));
    assert_eq!(cell, "P1");
    let mut came = drafts();
    came.dealt_with = Some(vec!["p1_questions".into()]);
    assert_eq!(w.returns(again, came), [], "P2 is passed, and K1 has nothing new");
    assert_ne!(w.version("follow"), first, "the new draft is asked about anew");
    assert!(
        !w.work.records.started.iter().any(|s| s.cell.as_str() == "P2"),
        "P2 never ran"
    );
}

// "Do not follow" with no words of what to change runs P1, which asks the owner in its words what to change and hands
// in no draft: nothing is asked anew, and nothing else runs. The owner's words then run P1, which answers them and
// hands in a new draft, which the engine asks about anew. Fails where a bare "Do not follow" leaves the owner waiting
// to be asked again while nothing is pending, or where P1's words to the owner are taken for a draft.
#[test]
fn do_not_follow_without_words_has_p1_ask_what_to_change_and_the_owner_s_words_bring_a_draft_asked_about_anew() {
    let mut w = drafted();
    let first = w.version("follow");
    let (draft, cell, ..) = round(&answers(&mut w, 2));
    assert_eq!(cell, "P1");
    let asks_back = Came::works(vec!["p1_questions".into()], vec![handed("p1_words", None)]);
    assert_eq!(w.returns(draft, asks_back), [], "P1's words to the owner run no cell");
    assert_eq!(w.version("follow"), first, "nothing is asked anew");
    assert_eq!(follows(&w).len(), 1);
    let said = w.on(Event::Said {
        to: To::Cell("P1".into()),
        words: "Put the red items first.".to_string(),
    });
    let (draft, cell, ..) = round(&said);
    assert_eq!(cell, "P1", "the owner's words run P1");
    let came = Came::works(
        vec!["p1_words".into()],
        vec![handed("policy_draft", None), handed("p1_words", None)],
    );
    assert_eq!(w.returns(draft, came), [], "the new draft is not answered yet");
    assert_ne!(w.version("follow"), first, "the new draft is asked about anew");
    assert_eq!(follows(&w).len(), 2);
}

// A work let on runs S1, then L1, which asks for a policy; P1 drafts one, the engine asks the owner whether to follow
// it, and the work does not wait: what the owner says before the answer runs K1, which keeps the items by the policy in
// force.
// The owner's answer "Follow", given while K1's round is under way, runs no cell at once and tells that round nothing;
// once the round ends, P2 adopts the draft, then K1 runs for the new policy. The work then waits at K1 for what happens
// next and has not ended. Fails where the question holds K1 back, where the answer "Follow" runs P1 or cuts into K1's
// round, or where the work ends at any cell.
#[test]
fn a_work_let_on_learns_the_project_adopts_the_draft_the_owner_follows_and_keeps_the_items_without_end() {
    let mut w = drafted();
    assert!(waits_at(&w, "K1"), "{:?}", w.decision());
    let effects = w.on(outside("talks"));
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

// P2 adopts a draft only once the owner has answered "Follow" to the question about that draft: the answer "Do not
// follow" runs P1, which drafts anew, the engine asks again, and P2 does not run until the owner answers "Follow" to
// the question about the new draft. Fails where P2 runs on another answer, or on an answer about an earlier draft.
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
    assert_eq!(
        w.work.asked_at_finish.len(),
        2,
        "each version is kept as the engine asked it"
    );
    let effects = answers(&mut w, 1);
    let (_, cell, ..) = round(&effects);
    assert_eq!(cell, "P2");
    assert_eq!(finished_cells(&w), ["S1", "L1", "P1", "P1"]);
}

// While the owner has not said to follow the latest draft, P2 holds back nothing: K1 runs for what the owner says before
// the answer, and once P1, run for the answer "do not follow", hands in nothing, P2 is passed and K1 runs for what the
// owner said while P1 ran. Fails where P2 adopts the draft or holds K1 back.
#[test]
fn after_do_not_follow_p2_is_passed_and_the_items_are_kept_by_the_policy_in_force() {
    let mut w = drafted();
    let effects = w.on(outside("talks"));
    let (keep, cell, ..) = round(&effects);
    assert_eq!(cell, "K1", "P1's question holds nothing");
    assert_eq!(w.returns(keep, hands_in(&[("notes", None)])), []);
    let effects = answers(&mut w, 2);
    let (draft, cell, ..) = round(&effects);
    assert_eq!(cell, "P1");
    assert_eq!(w.on(outside("talks")), [], "a round is under way");
    let effects = w.returns(draft, changes_nothing());
    let (_, cell, ..) = round(&effects);
    assert_eq!(cell, "K1", "P2 is passed");
}

// In a work that keeps the items: main's head and the design tree run no cell; the owner's words in a talk run K1 at
// once; a new session runs L1, and K1 goes on after it with what came while L1 ran; and where a new session and
// something for K1 come together, L1 runs first. What happened and another architect's words are gathered, which the
// tests below hold. Fails where any of them runs another cell, or K1 runs before L1 in a new session.
#[test]
fn each_new_thing_runs_the_cell_the_design_says_and_a_new_session_learns_the_project_first() {
    let mut w = keeping();
    for block in ["main", "tree"] {
        assert_eq!(w.on(outside(block)), [], "{block} runs no cell");
    }
    let effects = w.on(outside("talks"));
    let (keep, cell, ..) = round(&effects);
    assert_eq!(cell, "K1");
    assert_eq!(w.returns(keep, hands_in(&[("notes", None)])), []);
    let effects = w.on(outside("session"));
    let (learn, cell, ..) = round(&effects);
    assert_eq!(cell, "L1");
    assert_eq!(w.on(outside("talks")), [], "a round is under way");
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

/// How long K1 gathers at most: ten minutes.
const GATHERS_FOR: u64 = 600_000;

/// The blocks that started the run, by their names.
fn because_of(w: &W, run: RunId) -> BTreeSet<String> {
    let (because, _) = start_of(w, run);
    (because.iter())
        .filter_map(|cause| match cause {
            Cause::Changed { block, .. } => Some(block.as_str().to_string()),
            _ => None,
        })
        .collect()
}

// K1 gathers what happened and what other architects say, up to twenty new versions of the two together or ten
// minutes, as the design says; no other datum that runs it is gathered, so the owner's words, a new policy and the
// owner's switch run it at once. Fails where K1's file gathers another datum, more or fewer new versions or another time.
#[test]
fn k1_gathers_what_happened_and_what_the_architects_say_and_nothing_else() {
    let flow = architect();
    let place = flow.flow.place(&"K1".into()).expect("the flow has K1");
    let walk = Gathers {
        blocks: vec![BlockId::from("happened"), BlockId::from("architects")],
        versions: NonZeroU32::new(20).expect("twenty"),
    };
    let wait = GatherWait {
        written: "10m".to_string(),
        ms: GATHERS_FOR,
    };
    assert_eq!(flow.flow.cells()[place].gathers, Some(walk));
    assert_eq!(flow.cells[place].gathers_for, Some(wait));
    for id in ["S1", "L1", "P1", "P2"] {
        assert_eq!(cell(&flow, id).gathers, None, "{id}");
    }
}

// One thing that happened runs no round of K1: the engine says when the earliest will have waited ten minutes, a look
// before then runs and records nothing, and the look at that time records the finding once and begins K1's round. Fails
// where K1 runs at the entry, never runs for it, or runs early.
#[test]
fn one_thing_that_happened_runs_k1_only_once_it_has_waited_ten_minutes() {
    let mut w = keeping();
    let came = w.clock;
    let (effects, first) = w.on_and_place(outside("happened"));
    assert_eq!(effects, [], "the entry began a round");
    let waits = Decision::Wait {
        at: "K1".into(),
        on: vec![Waited::Gathering {
            since: first,
            gathered: 1,
        }],
    };
    assert_eq!(w.decision(), waits);
    assert_eq!(gathered_until(&w.flow, &w.work), Some(Time(came + GATHERS_FOR)));

    w.clock = came + GATHERS_FOR - 1;
    assert_eq!(w.on(Event::Look), [], "a look before the time began a round");
    assert!(w.work.records.gathered.is_empty());

    w.clock = came + GATHERS_FOR;
    let effects = w.on(Event::Look);
    let (run, cell, ..) = round(&effects);
    assert_eq!(cell, "K1");
    assert_eq!(because_of(&w, run), named(&["happened"]));
    assert_eq!(w.work.records.gathered.len(), 1);
}

// Twenty new versions of what happened and what other architects say, counted together, run K1 in the step that takes
// the twentieth, and nothing is recorded as gathered; nineteen run nothing. Fails where the two are counted apart, the
// count is another, or the run waits for the time.
#[test]
fn twenty_new_versions_of_what_happened_and_what_architects_say_run_k1_at_once() {
    let mut w = keeping();
    for n in 0..19 {
        let block = if n % 2 == 0 { "happened" } else { "architects" };
        assert_eq!(w.on(outside(block)), [], "version {} began a round", n + 1);
    }
    let effects = w.on(outside("architects"));
    let (run, cell, ..) = round(&effects);
    assert_eq!(cell, "K1");
    assert_eq!(because_of(&w, run), named(&["happened", "architects"]));
    assert!(w.work.records.gathered.is_empty());
}

// What the owner says in a talk and the owner's switch run K1 at once, though something that happened is gathered, and
// the round is told of what was gathered too. Fails where either waits for the time, or leaves out what was gathered.
#[test]
fn the_owner_s_words_and_the_switch_run_k1_at_once_with_what_was_gathered() {
    for block in ["talks", "answering"] {
        let mut w = keeping();
        assert_eq!(w.on(outside("happened")), [], "the entry began a round");
        let effects = w.on(outside(block));
        let (run, cell, ..) = round(&effects);
        assert_eq!(cell, "K1", "{block}");
        assert_eq!(because_of(&w, run), named(&["happened", block]), "{block}");
        assert!(w.work.records.gathered.is_empty(), "{block}");
    }
}

// A new policy runs K1 at once, though something that happened is gathered: the owner's answer "Follow" runs P2, which
// hands in the policy, and K1 runs for it and for what was gathered. Fails where K1 waits for the time after P2.
#[test]
fn a_new_policy_runs_k1_at_once_with_what_was_gathered() {
    let mut w = drafted();
    assert_eq!(w.on(outside("happened")), [], "the entry began a round");
    let effects = answers(&mut w, 1);
    let (adopt, cell, ..) = round(&effects);
    assert_eq!(cell, "P2");
    let effects = w.returns(adopt, hands_in(&[("policy", None)]));
    let (run, cell, ..) = round(&effects);
    assert_eq!(cell, "K1");
    assert_eq!(because_of(&w, run), named(&["happened", "policy"]));
    assert!(w.work.records.gathered.is_empty());
}

// A pause holds back what was gathered: a look after the ten minutes, while the work is paused, records nothing and
// begins nothing, and once the owner lets the work on, K1 runs for it with no look needed. Fails where the finding is
// recorded while paused, or letting on does not run K1.
#[test]
fn what_was_gathered_waits_out_a_pause_and_runs_k1_once_the_work_is_let_on() {
    let mut w = keeping();
    let came = w.clock;
    assert_eq!(w.on(outside("happened")), [], "the entry began a round");
    let paused = Event::Paused {
        by: Pauser::Person,
        why: None,
        waits_for: Vec::new(),
        batch: None,
    };
    assert_eq!(w.on(paused), []);
    w.clock = came + GATHERS_FOR + 1_000;
    assert_eq!(w.on(Event::Look), [], "a look while paused began a round");
    assert!(w.work.records.gathered.is_empty());
    let effects = w.on(Event::Resumed);
    let (_, cell, ..) = round(&effects);
    assert_eq!(cell, "K1");
}
