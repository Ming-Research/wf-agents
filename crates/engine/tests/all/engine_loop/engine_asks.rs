//! The question a test of an answer names, which the engine asks (design document `data-and-context`, 34): as a run
//! finishes having written a block the test reads, in the questions of the cell the test names, in the words the test
//! gives, not waited for and recommending the option the test looks for; anew on each version written; and kept with
//! the work as it was asked.

use std::collections::BTreeMap;

use engine::{Question, Way};

use super::questions::own;
use super::*;

/// The test the taking cell's condition names: the owner answered the drafting cell's question `go`, asked about its
/// latest proposal, with the first option, in the words the engine asks it in.
const FOLLOWED: &str = r#"
says = "The owner said to take the latest proposal"
kind = "answered"
reads = ["proposal"]

[question]
name = "go"
asked_in = "draft"
option = 1
ask = "Is the work to take this proposal as its rules?"

[[question.options]]
does = "Take it"
follows = "the proposal becomes the rules."

[[question.options]]
does = "Draft it anew"
follows = "the drafting cell changes it."
"#;

/// A drafting cell that a change the owner asks for runs, writing a proposal, with questions and words of its own; a
/// polishing cell that the owner's notes run, which writes the proposal as well and asks nothing; and an engine's cell
/// that takes the proposal as the rules where the test `followed` holds, its condition.
fn drafting() -> Compiled {
    let flow = r#"
        name = "drafting"
        order = ["draft", "polish", "take"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let draft = r#"
        title = "Draft"
        kind = "agent"
        line = "main"
        task = "Draft the rules the change asks for."
        watches = ["change", "draft_questions", "main_owner_messages"]
        outputs = ["proposal", "draft_questions"]

        [kinds]
        change = "latest"
        draft_questions = "all"
        main_owner_messages = { new_entries = 3 }
    "#;
    let polish = r#"
        title = "Polish"
        kind = "agent"
        line = "main"
        task = "Polish the proposal as the notes say."
        watches = ["notes"]
        outputs = ["proposal"]

        [kinds]
        notes = "latest"
    "#;
    let take = r#"
        title = "Take"
        kind = "engine"
        act = "merge"
        when = { test = "followed" }
        watches = ["proposal"]
        outputs = ["rules"]
    "#;
    let mut files = test_support::texts(&[
        ("lines/main.toml", ""),
        ("blocks/change.toml", "from = \"owner\"\n"),
        ("blocks/notes.toml", "from = \"owner\"\n"),
        ("blocks/proposal.toml", ""),
        ("blocks/rules.toml", "shown = true\n"),
        ("tests/followed.toml", FOLLOWED),
    ]);
    files.extend(own("draft"));
    let source = Source {
        flow: flow.to_string(),
        cells: [("draft", draft), ("polish", polish), ("take", take)]
            .iter()
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files,
    };
    compile(&source, &has(&["answer", "conversation"]))
        .unwrap_or_else(|faults| panic!("the definition does not compile: {}", test_support::short(&faults)))
}

/// The question the engine asks of each proposal, as the test's words give it.
fn go() -> Question {
    let way = |does: &str, follows: &str| Way {
        does: does.to_string(),
        follows: follows.to_string(),
    };
    Question::Asked {
        name: "go".to_string(),
        waits: false,
        recommends: Some(1),
        ask: "Is the work to take this proposal as its rules?".to_string(),
        options: vec![
            way("Take it", "the proposal becomes the rules."),
            way("Draft it anew", "the drafting cell changes it."),
        ],
        about: None,
        reasons: BTreeMap::new(),
    }
}

/// A work on the drafting flow whose drafting cell has handed in its first proposal, asking nothing.
fn proposed() -> W {
    let mut w = W {
        flow: drafting(),
        work: Work::default(),
        clock: START,
    };
    let (draft, cell, ..) = round(&w.on(wrote("change", Outsider::Person, true, None)));
    assert_eq!(cell, "draft");
    assert_eq!(
        w.returns(draft, hands_in(&[("proposal", None)])),
        [],
        "the taking cell is passed while the question is not answered"
    );
    w
}

/// The content of the latest version of the drafting cell's questions, and whether it changed their meaning.
fn latest_questions(w: &W) -> (String, bool) {
    let latest = (w.work.records.written.iter())
        .rfind(|v| v.block.as_str() == "draft_questions")
        .expect("a version of the drafting cell's questions");
    let content = w.work.contents[&(latest.block.clone(), latest.at)]
        .read()
        .expect("the text is held")
        .to_string();
    (content, latest.matters)
}

// As the drafting cell's run finishes having written the proposal, which the test reads, the engine asks the test's
// question in the drafting cell's questions, in the test's words, not waited for and recommending the option the test
// looks for, and keeps it as asked; the version of the cell's questions that says it is new to no cell. The answer the
// test looks for runs the taking cell, and not the drafting cell. Fails where the engine asks nothing, or where the
// question can be read only from a return.
#[test]
fn as_a_run_finishes_having_written_what_a_test_of_an_answer_reads_the_engine_asks_its_question_in_its_words() {
    let mut w = proposed();
    assert_eq!(w.work.records.questions.len(), 1, "the question is asked once");
    let asked = w.work.records.questions[0].clone();
    assert_eq!(
        (asked.name.as_str(), asked.cell.as_str(), asked.engine, asked.waits),
        ("go", "draft", true, false)
    );
    assert_eq!(w.work.question(&asked), Some(&go()));
    assert_eq!(w.work.asked_at_finish, BTreeMap::from([(asked.at, go())]));
    let (content, matters) = latest_questions(&w);
    assert_eq!(
        content,
        "go, 1: Is the work to take this proposal as its rules? [1. Take it] [2. Draft it anew] Recommends 1. Goes on."
    );
    assert!(!matters, "the ask is new to no cell");
    let version = w.version("go");
    let (_, cell, ..) = round(&w.answers("go", version, 1));
    assert_eq!(cell, "take", "the answer the question recommends runs no other cell");
}

// The other answer runs the drafting cell, the cell the question is asked in; the proposal it hands in for it is a new
// version, which the engine asks about anew, in place of the version before, so that the answer to that version holds
// the taking cell back no more than its own question does, and only an answer to the new one runs it. Fails where a
// version written after the question was asked is not asked about.
#[test]
fn another_answer_runs_the_cell_it_is_asked_in_and_each_version_written_is_asked_about_anew() {
    let mut w = proposed();
    let first = w.version("go");
    let (draft, cell, ..) = round(&w.answers("go", first, 2));
    assert_eq!(cell, "draft");
    assert_eq!(w.returns(draft, hands_in(&[("proposal", None)])), []);
    let second = w.version("go");
    assert!(second > first, "{first} {second}");
    let (content, _) = latest_questions(&w);
    assert!(content.starts_with(&format!("go, {second} for {first}: ")), "{content}");
    assert_eq!(w.work.asked_at_finish.len(), 2, "each version is kept as asked");
    let (_, cell, ..) = round(&w.answers("go", second, 1));
    assert_eq!(cell, "take");
}

// A run of a cell other than the one the question is asked in that writes a block the test reads is a new version as
// well: the engine asks anew, in the questions of the cell the test names, with that run, and the taking cell is passed
// until the owner answers the new version. Fails where only the runs of the cell the question is asked in are asked
// about.
#[test]
fn a_run_of_another_cell_writing_what_the_test_reads_has_the_engine_ask_anew_in_the_cell_the_test_names() {
    let mut w = proposed();
    let first = w.version("go");
    let (polish, cell, ..) = round(&w.on(wrote("notes", Outsider::Person, true, None)));
    assert_eq!(cell, "polish");
    assert_eq!(
        w.returns(polish, hands_in(&[("proposal", None)])),
        [],
        "the taking cell is passed: the polished proposal is not answered"
    );
    let asked = w.work.records.questions.last().expect("asked anew").clone();
    assert_eq!(
        (asked.name.as_str(), asked.cell.as_str(), asked.run, asked.engine),
        ("go", "draft", polish, true)
    );
    assert_eq!(w.work.asked_at_finish.get(&asked.at), Some(&go()));
    let second = w.version("go");
    assert!(second > first, "{first} {second}");
    let (_, cell, ..) = round(&w.answers("go", second, 1));
    assert_eq!(cell, "take", "the answer to the new version runs the taking cell");
}
