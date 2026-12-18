//! What the engine asks the owner as a run finishes, the question a test of an answer names: kept with the version of
//! the question it is, in the words the test gave, and read back with the work, so that it reads as it was asked.

use engine::Question;
use store::{Divergence, Entry, Fault};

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

/// A drafting cell that a change the owner asks for runs, writing a proposal, with questions of its own and its line's
/// owner messages; and
/// an engine's cell that takes the proposal as the rules where the test `followed` holds, its condition.
fn proposing() -> Compiled {
    let flow = r#"
        name = "proposing"
        order = ["draft", "take"]
        [limits]
        runs = 3
        returns = 2
        calls = 3
        leaves = 3
    "#;
    let draft = r#"
        title = "Draft"
        kind = "agent"
        effort = "high"
        line = "main"
        task = "Draft the rules the change asks for."
        watches = ["change", "draft_questions", "main_owner_messages"]
        outputs = ["proposal", "draft_questions"]

        [kinds]
        change = "latest"
        draft_questions = "all"
        main_owner_messages = { new_entries = 3 }
    "#;
    let take = r#"
        title = "Take"
        kind = "engine"
        act = "merge"
        when = { test = "followed" }
        watches = ["proposal"]
        outputs = ["rules"]
    "#;
    let parts = [
        ("lines/main.toml", ""),
        ("blocks/change.toml", "from = \"owner\"\n"),
        ("blocks/proposal.toml", ""),
        ("blocks/rules.toml", "shown = true\n"),
        ("tests/followed.toml", FOLLOWED),
        (
            "blocks/draft_questions.toml",
            "from = \"answer\"\nrecords_entries = true\ninterrupts = true\n[writes]\n\
             text = \"{question}, {version}: {option}, {does}.\"\n\
             asked = \"{question}, {version}: {ask}{options}{recommends}{waits}\"\n\
             asked_anew = \"{question}, {version} for {was}: {ask}{options}{recommends}{waits}\"\n\
             option = \" [{option}. {does}]\"\nrecommends = \" Recommends {option}.\"\nwaits = \" Waits.\"\n\
             goes_on = \" Goes on.\"\nwithdrawn = \"{question}, {version}: {was} withdrawn.{reason}\"\n\
             why = \" Why: {why}\"\n",
        ),
        (
            "../data/of_a_line/owner_messages.toml",
            "name = \"{line}_owner_messages\"\nfrom = \"conversation\"\nrecords_entries = true\ninterrupts = true\nput_in = true\n[writes]\n\
             text = \"{words}\"\nheader = \"From the owner.\"\npaused = \"Paused.\"\nreplied = \"Replied.\"\n",
        ),
    ];
    let source = Source {
        flow: flow.to_string(),
        cells: [("draft", draft), ("take", take)]
            .iter()
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files: test_support::texts(&parts),
    };
    let has = Has {
        sources: ["answer", "conversation"].map(str::to_string).into(),
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    compile(&source, &has)
        .unwrap_or_else(|faults| panic!("the definition does not compile: {}", test_support::short(&faults)))
}

/// A work on the proposing flow whose drafting cell handed in its first proposal, which the engine asked about.
fn proposed(driver: Driver) -> Driver {
    let mut d = Driver {
        flow: proposing(),
        ..driver
    };
    d.wrote("change", Outsider::Person, None);
    d.end(hands_in(&[("proposal", None)]));
    d
}

// Reference: the table `asked_at_finish` in db/schema.sql. The driver saves after each thing and loads back from a
// store opened anew, and compares. Fails where the question the engine asked as the drafting cell's run finished is
// not kept, or is read back under another version or in other words, so that the owner's answer to it could not be
// taken.
#[test]
fn what_the_engine_asks_as_a_run_finishes_is_kept_with_its_version_and_loads_back_as_asked() {
    let d = proposed(Driver::saved());
    let saving = d.saving.as_ref().expect("the work is saved");
    let kept = saving.db.open().load(saving.work).expect("the work loads");
    let asked = kept.records.questions.last().expect("the engine asked the question");
    assert!(asked.engine && asked.name == "go", "{asked:?}");
    let Some(Question::Asked {
        ask,
        recommends,
        waits,
        options,
        ..
    }) = kept.asked_at_finish.get(&asked.at)
    else {
        panic!("the question is kept: {:?}", kept.asked_at_finish);
    };
    assert_eq!(ask, "Is the work to take this proposal as its rules?");
    assert_eq!((*recommends, *waits, options.len()), (Some(1), false, 2));
    assert_eq!(kept.question(asked), kept.asked_at_finish.get(&asked.at));
}

// Reference: decision tables-only-added-to: what the engine asked, kept, is never changed or left out. Fails where a
// work whose question the store holds is saved with it in other words, or without it.
#[test]
fn what_the_engine_asked_as_a_run_finished_is_refused_changed_or_missing() {
    let d = proposed(Driver::new());
    let db = Db::new();
    let mut store = db.open();
    let work = first_work(&mut store);
    store.save(work, &d.work).expect("the work is saved");
    let at = *d.work.asked_at_finish.keys().next().expect("the engine asked");
    let mut changed = d.work.clone();
    if let Some(Question::Asked { ask, .. }) = changed.asked_at_finish.get_mut(&at) {
        ask.push_str(" Or not?");
    }
    let diverged = |how| Fault::Diverged {
        table: "asked_at_finish",
        entry: Entry::At(at),
        how,
    };
    assert_eq!(store.save(work, &changed), Err(diverged(Divergence::Changed)));
    let mut missing = d.work.clone();
    missing.asked_at_finish.clear();
    assert_eq!(store.save(work, &missing), Err(diverged(Divergence::Missing)));
    assert_eq!(store.load(work), Ok(d.work));
}
