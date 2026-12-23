//! Two flows side by side: the engine runs the engineer's flow and the deliver flow as the repository defines them,
//! with the test carriers, and a deliverable made of an engineer's item is delivered once that item merges, and an
//! engineer's item that depends on the deliverable starts once it is delivered.

use std::path::PathBuf;
use std::process::Command;

use crate::engine::starting::get_json;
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
        add("Deliver it", "deliver", Some("3")),
        "Added item #5 with its work W5: it runs while it is open or a running item of its project depends on it; `wf-agents open 5` opens it.\n"
    );
    add("Build on it", "engineer", Some("5"));
    engine.says(&["open", "7"]);
    engine.says(&["open", "5"]);
    let list = plain(&engine.says(&["list"]));
    assert!(
        list.contains(
            "\n#5 (project script) \"Deliver it\" at level 1, W5 on deliver, after #3: waits at V1 for the items it \
             depends on to end: #3\n"
        ),
        "{list}"
    );
    // The items it depends on merging, not the owner, let it start.
    assert!(
        list.contains(
            "\n#7 (project script) \"Build on it\" at level 1, W7 on engineer, after #5: waits at S1 for the items it \
             depends on to end: #5\n"
        ),
        "{list}"
    );

    // Once #3 merges, the deliverable is delivered and lets #7 on: it no longer waits for #5. Its own run to its merge
    // goes as #3's did.
    engine.says(&["open", "3"]);
    engine.until(&["list", "--all"], |line| {
        plain_line(line).starts_with("#7 (project script) \"Build on it\" at level 1, W7 on engineer, after #5: ")
            && !line.contains("for the items it depends on to end")
    });
    let list = plain(&engine.says(&["list", "--all"]));
    assert!(
        list.contains("#3 (project script) \"Build it\" at level 1, W3 on engineer: merged\n"),
        "{list}"
    );
    assert!(
        list.contains("#5 (project script) \"Deliver it\" at level 1, W5 on deliver, after #3: merged\n"),
        "{list}"
    );
    let shown = engine.says(&["show", "5"]);
    assert!(shown.contains("\n  V1: done, its record being run "), "{shown}");
    assert!(shown.contains("\n  delivered: 1 version, the latest "), "{shown}");
    assert!(
        shown.contains("\n  background: 1 version, the latest 22 characters, by the session architect\n"),
        "{shown}"
    );
}

#[test]
fn the_command_line_and_browser_read_the_saved_completion_and_its_evidence() {
    let script = r#"
[took]
ms = 0

[[flows.engineer.rounds]]
cell = "I1"
hands_in = [
    { block = "code", content = "Keep the current configuration." },
    { block = "evidence", content = "The branch has no changes against the reviewed baseline." },
    { block = "title", content = "Keep the current configuration" },
    { block = "work_result", value = "no_change" },
]

[[flows.engineer.rounds]]
cell = "M1"
hands_in = [
    { block = "completion_checked", value = "yes" },
    { block = "completion_proof", content = '{"head":"2222222222222222222222222222222222222222","main":"1111111111111111111111111111111111111111","version_numbers":{"main":1}}' },
]

[[flows.engineer.rounds]]
cell = "M2"
hands_in = [
    { block = "completed", content = "Completed without changes. The work's branch at 2222222222222222222222222222222222222222 leaves main at 1111111111111111111111111111111111111111 unchanged." },
    { block = "completion_proof", content = '{"head":"2222222222222222222222222222222222222222","main":"1111111111111111111111111111111111111111","version_numbers":{"main":1}}' },
]
"#;
    let place = Place::new(script);
    let engine = Engine::start_with(run_both(&place));
    engine.add(&[
        "add",
        "--title",
        "Keep the configuration",
        "--flow",
        "engineer",
        "--project",
        "script",
        "--write",
        "background=Review the existing configuration.",
    ]);
    engine.says(&["open", "3"]);
    engine.until(&["list", "--all"], |line| {
        let line = plain_line(line);
        line.starts_with("#3 ") && line.ends_with("completed without changes")
    });
    let page = get_json(engine.port, "/api/v1/works/3");
    let blocks = page["blocks"].as_array().unwrap();
    let latest = |name: &str| {
        blocks.iter().find(|block| block["name"] == name).unwrap()["versions"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
    };
    assert_eq!(latest("completed")["at"], latest("completion_proof")["at"]);
    let mut versions = Vec::new();
    for name in ["code", "evidence", "completed", "completion_proof"] {
        let number = latest(name)["number"].as_u64().unwrap();
        let version = get_json(engine.port, &format!("/api/v1/works/3/versions/{name}/{number}"));
        let text = engine.says(&["text", "3", name, "--whole"]);
        assert!(text.contains(version["content"].as_str().unwrap()), "{text}");
        versions.push(version);
    }
    let browser: serde_json::Value =
        serde_json::from_str(include_str!("../../../../../client/src/works/completed-record.json")).unwrap();
    assert_eq!(
        browser,
        serde_json::json!({ "state": page["summary"]["state"], "versions": versions })
    );
    let open = engine.says(&["list"]);
    assert!(
        !open.lines().any(|line| plain_line(line).starts_with("#3 ")),
        "the open item list includes a completed work: {open}"
    );
}
