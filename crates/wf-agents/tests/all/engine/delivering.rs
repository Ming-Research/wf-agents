//! Two flows side by side: the engine runs the engineer's flow and the deliver flow as the repository defines them,
//! with the test carriers, and a deliverable made of an engineer's item is delivered once that item merges, and an
//! engineer's item that depends on the deliverable starts once it is delivered.

use std::path::PathBuf;
use std::process::Command;

use crate::engine::{Engine, Place, home_flow, plain, plain_line};

/// A script that says nothing of any cell, so that each round hands in what its cell writes, a choice with its first
/// value; its rounds take no time.
const SCRIPT: &str = "[took]\nms = 0\n";

/// A flow's definition in the repository.
fn defined(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow").join(name)
}

/// `wf-agents run` on the engineer's flow, the deliver flow and the flow the homes of the items run on ([`home_flow`]),
/// on any free port, making the data directory's store.
fn run_both(place: &Place) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_wf-agents"));
    command
        .arg("run")
        .arg("--data")
        .arg(place.data())
        .arg("--flow")
        .arg(defined("engineer"))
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
fn a_deliverable_made_of_an_engineers_item_is_delivered_once_it_merges_and_lets_on_what_depends_on_it() {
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
            "background=What it is to deliver.",
        ];
        args.extend(after.map(|after| ["--depends-on", after]).into_iter().flatten());
        engine.add(&args)
    };
    add("Build it", "engineer", None);
    assert_eq!(
        add("Deliver it", "deliver", Some("2")),
        "Added item #4 with its work W4, paused: let it on with `wf-agents resume 4`.\n"
    );
    add("Build on it", "engineer", Some("4"));
    engine.says(&["resume", "6"]);
    engine.says(&["resume", "4"]);
    let list = plain(&engine.says(&["list"]));
    assert!(
        list.contains(
            "\n#4 (project script) \"Deliver it\" at level 1, W4 on deliver, after #2: waits at V1 for the items it \
             depends on to merge: #2\n"
        ),
        "{list}"
    );
    // The items it depends on merging, not the owner, let it start.
    assert!(
        list.contains(
            "\n#6 (project script) \"Build on it\" at level 1, W6 on engineer, after #4: waits at S1 for the items it \
             depends on to merge: #4\n"
        ),
        "{list}"
    );

    // Once #2 merges, the deliverable is delivered and lets #6 on: it no longer waits for #4. Its own run to its merge
    // goes as #2's did.
    engine.says(&["resume", "2"]);
    engine.until(&["list", "--all"], |line| {
        plain_line(line).starts_with("#6 (project script) \"Build on it\" at level 1, W6 on engineer, after #4: ")
            && !line.contains("for the items it depends on to merge")
    });
    let list = plain(&engine.says(&["list", "--all"]));
    assert!(
        list.contains("#2 (project script) \"Build it\" at level 1, W2 on engineer: merged\n"),
        "{list}"
    );
    assert!(
        list.contains("#4 (project script) \"Deliver it\" at level 1, W4 on deliver, after #2: merged\n"),
        "{list}"
    );
    let shown = engine.says(&["show", "4"]);
    assert!(shown.contains("\n  V1: done, its record being run "), "{shown}");
    assert!(shown.contains("\n  delivered: 1 version, the latest "), "{shown}");
    assert!(
        shown.contains("\n  background: 1 version, the latest 22 characters, by the owner\n"),
        "{shown}"
    );
}
