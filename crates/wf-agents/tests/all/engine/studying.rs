//! Two flows side by side: the engine runs the engineer's flow and the study flow as the repository defines them, with
//! the test carriers. A study ends with its conclusion, which `wf-agents text` gives, and an engineer's item that
//! depends on the study starts once the study has ended.

use std::path::PathBuf;
use std::process::Command;

use crate::engine::{Engine, Place, home_flow, plain, plain_line};

/// A script whose rounds take no time, and whose study hands in this conclusion.
const SCRIPT: &str = r#"
[took]
ms = 0

[[flows.study.rounds]]
cell = "R1"
hands_in = [{ block = "conclusion", content = "Make two items: the reader, then the writer." }]
"#;

/// A flow's definition in the repository.
fn defined(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow").join(name)
}

/// `wf-agents run` on the engineer's flow, the study flow, the deliver flow and the flow the homes of the items run on
/// ([`home_flow`]), on any free port, making the data directory's store.
fn run_both(place: &Place) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wf-agents"));
    command
        .arg("run")
        .arg("--data")
        .arg(place.data())
        .arg("--flow")
        .arg(defined("engineer"))
        .arg("--flow")
        .arg(defined("study"))
        .arg("--flow")
        .arg(defined("deliver"))
        .arg("--flow")
        .arg(home_flow())
        .arg("--script")
        .arg(place.script())
        .args(["--port", "0"]);
    if !place.data().join("store.sqlite").exists() {
        command.arg("--new");
    }
    command
}

#[test]
fn a_study_ends_with_its_conclusion_which_the_architect_reads_and_lets_on_the_item_that_depends_on_it() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start_with(run_both(&place));
    let add = |title: &str, flow: &str, after: Option<&str>| {
        let mut args = vec![
            "add",
            "--title",
            title,
            "--flow",
            flow,
            "--project",
            "script",
            "--write",
            "background=What is to be studied.",
        ];
        args.extend(after.map(|after| ["--depends-on", after]).into_iter().flatten());
        engine.add(&args)
    };
    add("Study it", "study", None);
    add("Build on it", "engineer", Some("3"));
    // Opening the dependent item also opens its study. Hold the zero-time study until the list has seen the wait.
    // The extra CLI call sets the hold through the engine, which the script cannot do.
    engine.says(&["hold", "3", "--why", "Read the wait before the study ends."]);
    engine.says(&["open", "5"]);
    // The item that depends on the study waits for it to have ended, not for the owner.
    let list = plain(&engine.says(&["list"]));
    assert!(
        list.contains(
            "\n#5 (project script) \"Build on it\" at level 1, W5 on engineer, after #3: waits at S1 for the items it \
             depends on to merge: #3\n"
        ),
        "{list}"
    );

    // Once the study ends, #5 is let on: it no longer waits for #3. Its own run to its merge goes as that of the
    // engineer's item of the test of a deliverable (`delivering`).
    engine.says(&["unhold", "3", "--why", "The list showed the wait."]);
    engine.until(&["list", "--all"], |line| {
        plain_line(line).starts_with("#5 (project script) \"Build on it\" at level 1, W5 on engineer, after #3: ")
            && !line.contains("for the items it depends on to merge")
    });
    let list = plain(&engine.says(&["list", "--all"]));
    assert!(
        list.contains("#3 (project script) \"Study it\" at level 1, W3 on study: merged\n"),
        "{list}"
    );
    // What the study handed in stays in its item, for whoever splits the work after it.
    let shown = engine.says(&["show", "3"]);
    assert!(shown.contains("\n  conclusion: 1 version, the latest "), "{shown}");
    let text = engine.says(&["text", "3", "conclusion"]);
    assert!(text.contains("Make two items: the reader, then the writer."), "{text}");
}

// What is new in an item the command line added is the text it was added with, and the study flow's card shows that text:
// a clear with no place clears all that is new, and a clear up to a place leaves what was written after it new.
#[test]
fn a_clear_with_no_place_clears_all_that_is_new_and_one_up_to_a_place_leaves_what_was_written_after_it() {
    let place = Place::new(SCRIPT);
    let engine = Engine::start_with(run_both(&place));
    engine.add(&[
        "add",
        "--title",
        "Study it",
        "--flow",
        "study",
        "--project",
        "script",
        "--write",
        "background=What is to be studied.",
    ]);
    let new = "\nFollowed: yes, with 0 unread messages and 1 new section of the card (clear the sections with `wf-agents clear 3`):\n  section background\n";
    let shown = engine.says(&["show", "3"]);
    assert!(shown.contains(new), "{shown}");
    let cleared = engine.says(&["clear", "3"]);
    let said = "Cleared what was new in the card of work W3 up to place ";
    assert!(
        cleared.starts_with(said) && cleared.ends_with(": 1 section was new.\n"),
        "{cleared}"
    );
    let upto = cleared[said.len()..].split(':').next().expect("the place");
    let nothing = "\nFollowed: yes, and nothing is new.\n";
    assert!(engine.says(&["show", "3"]).contains(nothing));
    // What is written after the clear is new again, a clear up to the place the first one cleared leaves it so, and a
    // clear with no place clears it.
    engine.says(&[
        "write",
        "3",
        "background",
        "--text",
        "What is to be studied, said more exactly.",
        "--why",
        "The first words left out a case.",
    ]);
    let shown = engine.says(&["show", "3"]);
    assert!(shown.contains(new), "{shown}");
    engine.says(&["clear", "3", "--upto", upto]);
    let shown = engine.says(&["show", "3"]);
    assert!(shown.contains(new), "{shown}");
    let cleared = engine.says(&["clear", "3"]);
    assert!(cleared.ends_with(": 1 section was new.\n"), "{cleared}");
    assert!(engine.says(&["show", "3"]).contains(nothing));
}
