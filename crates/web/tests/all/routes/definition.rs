//! `GET /api/v1/flows/{name}`: the definition of a flow, compiled or with its faults.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::routes::given::{the_engine_s, the_engineer_s_flow};
use crate::routes::{SHOWN, Shared, ask, edit, get_json, has, serve, set, tiny};

#[tokio::test]
async fn a_definition_that_compiles_is_given_whole_as_the_page_reads_it() {
    let router = serve(&Shared::new(Ok(tiny())));
    let limits = |runs| json!({ "runs": runs, "returns": 2, "calls": 40, "leaves": 3 });
    let may_merge = json!({
        "name": "may_merge",
        "words": "The owner let the work merge",
        "file": "tests/may_merge.toml",
        "kind": "all",
        "reads": ["go"],
        "is": "yes",
    });
    // Each cell is given as its file writes it: what it watches and what it reads, each a datum or a group with the
    // blocks it stands for, what it does when one it watches is new, and each block it is given, with its kind and the
    // list that gives it. An engine's cell is given nothing.
    let watched = |name: &str| json!({ "name": name, "blocks": [name], "do": null });
    let given = |block: &str| json!({ "block": block, "kind": "lastAndLatest", "list": "watches" });
    assert_eq!(
        get_json(&router, "/api/v1/flows/shown").await,
        json!({
            "state": "compiled",
            "flow": {
                "name": "tiny",
                "limits": limits(3),
                "lines": [{
                    "name": "engineer",
                    "cells": ["plan", "review"],
                    "levelsAbove": 0,
                    "file": "lines/engineer.toml",
                    "readsOnly": false,
                    "testsOnly": false,
                    "rules": [],
                }],
                "tests": [may_merge],
                "tools": [],
                "groups": [],
                "card": [],
                "everyAgent": { "reads": [], "kinds": {} },
                "cells": [
                    {
                        "id": "plan",
                        "title": "Plan",
                        "kind": "agent",
                        "line": "engineer",
                        "task": "Write the plan from the request.",
                        "taskFile": null,
                        "act": null,
                        "effort": "high",
                        "takesMain": false,
                        "takesTurn": false,
                        "when": [],
                        "requires": [],
                        "watches": [watched("request"), watched("opinions")],
                        "reads": [],
                        "given": [given("request"), given("opinions")],
                        "outputs": ["plan"],
                        "mustWrite": [],
                        "tools": [],
                        "limits": limits(3),
                    },
                    {
                        "id": "review",
                        "title": "Review",
                        "kind": "agent",
                        "line": "engineer",
                        "task": "Review the plan.\nSay whether it is content.",
                        "taskFile": null,
                        "act": null,
                        "effort": "high",
                        "takesMain": false,
                        "takesTurn": false,
                        "when": [],
                        "requires": [],
                        "watches": [watched("plan")],
                        "reads": [],
                        "given": [given("plan")],
                        "outputs": ["opinions", "content"],
                        "mustWrite": ["content"],
                        "tools": [],
                        "limits": limits(5),
                    },
                    {
                        "id": "merge",
                        "title": "Merge",
                        "kind": "engine",
                        "line": null,
                        "task": null,
                        "taskFile": null,
                        "act": "merge",
                        "effort": null,
                        "takesMain": false,
                        "takesTurn": false,
                        "when": [],
                        "requires": [{ "on": "test", "test": may_merge }],
                        "watches": [watched("content")],
                        "reads": [],
                        "given": [],
                        "outputs": [],
                        "mustWrite": [],
                        "tools": [],
                        "limits": limits(3),
                    },
                ],
                "blocks": [
                    {
                        "name": "content",
                        "values": ["yes", "no"],
                        "default": null,
                        "what": null,
                        "writes": [],
                        "writtenBy": { "cells": ["review"], "people": false, "note": false, "outside": null },
                        "readBy": { "cells": ["merge"], "conditions": [], "tests": [], "shown": false },
                    },
                    {
                        "name": "go",
                        "values": ["yes", "no"],
                        "default": null,
                        "what": null,
                        "writes": [],
                        "writtenBy": { "cells": [], "people": true, "note": false, "outside": null },
                        "readBy": { "cells": [], "conditions": [], "tests": ["may_merge"], "shown": false },
                    },
                    {
                        "name": "opinions",
                        "values": null,
                        "default": null,
                        "what": null,
                        "writes": [],
                        "writtenBy": { "cells": ["review"], "people": true, "note": false, "outside": null },
                        "readBy": { "cells": ["plan"], "conditions": [], "tests": [], "shown": false },
                    },
                    {
                        "name": "plan",
                        "values": null,
                        "default": null,
                        "what": null,
                        "writes": [],
                        "writtenBy": { "cells": ["plan"], "people": false, "note": false, "outside": null },
                        "readBy": { "cells": ["review"], "conditions": [], "tests": [], "shown": false },
                    },
                    {
                        "name": "request",
                        "values": null,
                        "default": null,
                        "what": null,
                        "writes": [],
                        "writtenBy": { "cells": [], "people": true, "note": false, "outside": null },
                        "readBy": { "cells": ["plan"], "conditions": [], "tests": [], "shown": false },
                    },
                ],
            },
        })
    );
}

// A line whose file says its agents change only the project's tests is given so, as written; the definition above holds
// a line that says neither kind.
#[tokio::test]
async fn a_line_that_changes_only_the_tests_is_given_so() {
    let source = set(tiny(), "lines/engineer.toml", "tests_only = true\n");
    let router = serve(&Shared::new(Ok(source)));
    let answer = get_json(&router, "/api/v1/flows/shown").await;
    let line = &answer["flow"]["lines"][0];
    assert_eq!(
        (&line["name"], &line["testsOnly"], &line["readsOnly"]),
        (&json!("engineer"), &json!(true), &json!(false))
    );
}

#[tokio::test]
async fn a_condition_is_given_with_its_block_and_value_or_with_its_test_as_declared() {
    let source = set(
        tiny(),
        "blocks/content.toml",
        "values = [\"yes\", \"no\"]\nshown = true\n",
    );
    let source = edit(
        source,
        "cells/review.toml",
        "limit = 5",
        "limit = 5\nwhen = { test = \"may_merge\" }",
    );
    let mut source = edit(
        source,
        "flow.toml",
        r#"order = ["plan", "review", "merge"]"#,
        r#"order = ["plan", "review", "redo", "merge"]"#,
    );
    let redo = "title = \"Redo\"\nkind = \"engine\"\nact = \"check\"\nwhen = { content = \"no\" }\n";
    source.cells.insert("redo".to_string(), redo.to_string());
    let router = serve(&Shared::new(Ok(source)));
    let answer = get_json(&router, "/api/v1/flows/shown").await;
    assert_eq!(
        answer["flow"]["cells"][1]["when"],
        json!([{
            "on": "test",
            "test": {
                "name": "may_merge",
                "words": "The owner let the work merge",
                "file": "tests/may_merge.toml",
                "kind": "all",
                "reads": ["go"],
                "is": "yes",
            },
        }])
    );
    assert_eq!(
        answer["flow"]["cells"][2]["when"],
        json!([{ "on": "block", "block": "content", "value": "no" }])
    );
    assert_eq!(
        answer["flow"]["blocks"][0]["readBy"],
        json!({ "cells": ["merge"], "conditions": ["redo"], "tests": [], "shown": true })
    );
}

#[tokio::test]
async fn how_a_cell_takes_a_block_and_what_a_block_is_are_given_as_written() {
    let source = set(tiny(), "blocks/plan.toml", "what = \"What will be done.\"\n");
    let source = edit(
        source,
        "cells/review.toml",
        "must_write = [\"content\"]",
        "must_write = [\"content\"]\n\n[do]\nplan = \"Review what changed in it.\"",
    );
    let source = edit(
        source,
        "cells/plan.toml",
        "request = \"last_and_latest\"",
        "request = \"all\"",
    );
    let router = serve(&Shared::new(Ok(source)));
    let answer = get_json(&router, "/api/v1/flows/shown").await;
    assert_eq!(
        answer["flow"]["cells"][1]["watches"],
        json!([{ "name": "plan", "blocks": ["plan"], "do": "Review what changed in it." }])
    );
    // Each block an agent's cell watches is given to it in the kind it names; what it does for one it leaves unsaid
    // is none; an engine's cell is given nothing.
    assert_eq!(
        answer["flow"]["cells"][0]["given"],
        json!([
            { "block": "request", "kind": "all", "list": "watches" },
            { "block": "opinions", "kind": "lastAndLatest", "list": "watches" },
        ])
    );
    assert_eq!(answer["flow"]["cells"][0]["watches"][0]["do"], json!(null));
    assert_eq!(answer["flow"]["cells"][2]["given"], json!([]));
    let plan = &answer["flow"]["blocks"][3];
    assert_eq!(
        (&plan["name"], &plan["what"]),
        (&json!("plan"), &json!("What will be done."))
    );
}

// What a cell gathers before it runs is given as its file writes it, the wait as its text and not as the time the engine
// reads from it (principle definitions-shown-as-written); a cell that gathers nothing is given no `gathers` at all, so
// that the page's copy of a flow with no such cell stays as it was. Fails where the key is dropped, rewritten or given
// for a cell that has none.
#[tokio::test]
async fn what_a_cell_gathers_is_given_as_its_file_writes_it_and_a_cell_that_gathers_nothing_is_given_none() {
    let source = edit(
        tiny(),
        "cells/review.toml",
        "must_write = [\"content\"]",
        "must_write = [\"content\"]\n\n[gathers]\ndata = [\"plan\"]\nwait = \"10m\"\nversions = 20",
    );
    let router = serve(&Shared::new(Ok(source)));
    let answer = get_json(&router, "/api/v1/flows/shown").await;
    let cells = &answer["flow"]["cells"];
    assert_eq!(
        cells[1]["gathers"],
        json!({ "data": ["plan"], "wait": "10m", "versions": 20 }),
        "{answer}"
    );
    assert_eq!(cells[0].get("gathers"), None, "{answer}");
}

#[tokio::test]
async fn what_a_cell_does_for_a_datum_it_does_not_watch_is_a_fault_named_by_watching() {
    let source = edit(
        tiny(),
        "cells/review.toml",
        "must_write = [\"content\"]",
        "must_write = [\"content\"]\n\n[do]\nopinions = \"Answer them.\"",
    );
    let router = serve(&Shared::new(Ok(source)));
    assert_eq!(
        get_json(&router, "/api/v1/flows/shown").await,
        json!({
            "state": "faults",
            "faults": [
                {
                    "file": "cells/review.toml",
                    "field": "do.opinions",
                    "what": { "kind": "notWatched", "block": "opinions" },
                },
            ],
        })
    );
}

#[tokio::test]
async fn a_block_the_outside_writes_is_given_with_the_name_of_its_source_and_a_block_a_test_reads_with_the_test() {
    let source = set(tiny(), "blocks/request.toml", "from = \"main\"\n");
    let source = edit(
        source,
        "tests/may_merge.toml",
        "reads = [\"go\"]",
        "reads = [\"go\", \"content\"]",
    );
    let router = serve(&Shared::new(Ok(source)));
    let answer = get_json(&router, "/api/v1/flows/shown").await;
    let blocks = &answer["flow"]["blocks"];
    assert_eq!(
        blocks[4]["writtenBy"],
        json!({ "cells": [], "people": false, "note": false, "outside": "main" })
    );
    assert_eq!(blocks[0]["readBy"]["tests"], json!(["may_merge"]));
    assert_eq!(answer["flow"]["tests"][0]["reads"], json!(["go", "content"]));
}

/// The first fault an answer gives for this file, whatever faults other files give before it.
fn fault_in(answer: &Value, file: &str) -> Value {
    let faults = answer["faults"].as_array().expect("the answer gives faults");
    let fault = faults.iter().find(|fault| fault["file"] == file);
    fault
        .unwrap_or_else(|| panic!("no fault in {file}: {faults:?}"))
        .clone()
}

#[tokio::test]
async fn the_faults_of_named_tests_and_of_sources_are_given_with_their_blocks() {
    let source = set(tiny(), "blocks/request.toml", "from = \"mirror\"\n");
    let source = edit(
        source,
        "tests/may_merge.toml",
        "reads = [\"go\"]",
        "reads = [\"content\"]",
    );
    let source = edit(
        source,
        "cells/plan.toml",
        "kind = \"agent\"",
        "kind = \"agent\"\nrequires = { test = \"may_merge\" }",
    );
    let source = edit(
        source,
        "cells/review.toml",
        "kind = \"agent\"",
        "kind = \"agent\"\nrequires = { test = \"may_merge\" }",
    );
    let router = serve(&Shared::new(Ok(source)));
    let read = |block: &str| json!({ "test": "may_merge", "block": block });
    let mut not_before = read("content");
    not_before["kind"] = json!("testNotWrittenBefore");
    let mut own = read("content");
    own["kind"] = json!("testOnOwnOutput");
    assert_eq!(
        get_json(&router, "/api/v1/flows/shown").await,
        json!({
            "state": "faults",
            "faults": [
                { "file": "cells/plan.toml", "field": "requires.test", "what": not_before },
                { "file": "cells/review.toml", "field": "requires.test", "what": own },
                { "file": "blocks/go.toml", "field": "", "what": { "kind": "noReader", "block": "go" } },
                {
                    "file": "blocks/request.toml",
                    "field": "from",
                    "what": { "kind": "unknownSource", "block": "request", "source": "mirror" },
                },
            ],
        })
    );

    let source = edit(
        tiny(),
        "tests/may_merge.toml",
        "kind = \"all\"\nreads = [\"go\"]\nis = \"yes\"",
        "kind = \"none_standing\"\nreads = [\"content\"]\nis = \"no\"",
    );
    let source = edit(
        source,
        "cells/plan.toml",
        "outputs = [\"plan\"]",
        "outputs = [\"plan\", \"content\"]",
    );
    let router = serve(&Shared::new(Ok(source)));
    let faults = get_json(&router, "/api/v1/flows/shown").await;
    assert_eq!(
        fault_in(&faults, "tests/may_merge.toml"),
        json!({
            "file": "tests/may_merge.toml",
            "field": "reads[0]",
            "what": { "kind": "standingWrittenByTwo", "test": "may_merge", "block": "content", "cell": "review" },
        })
    );

    let source = edit(tiny(), "tests/may_merge.toml", "reads = [\"go\"]", "reads = []");
    let router = serve(&Shared::new(Ok(source)));
    let faults = get_json(&router, "/api/v1/flows/shown").await;
    assert_eq!(
        fault_in(&faults, "tests/may_merge.toml"),
        json!({
            "file": "tests/may_merge.toml",
            "field": "reads",
            "what": { "kind": "readsEmpty", "test": "may_merge" },
        })
    );
}

#[tokio::test]
async fn a_block_a_cell_must_write_that_is_not_among_its_outputs_is_a_fault_given_with_the_block() {
    let source = edit(
        tiny(),
        "cells/review.toml",
        "must_write = [\"content\"]",
        "must_write = [\"content\", \"plan\"]",
    );
    let router = serve(&Shared::new(Ok(source)));
    assert_eq!(
        get_json(&router, "/api/v1/flows/shown").await,
        json!({
            "state": "faults",
            "faults": [
                {
                    "file": "cells/review.toml",
                    "field": "must_write[1]",
                    "what": { "kind": "notAnOutput", "block": "plan" },
                },
            ],
        })
    );
}

#[tokio::test]
async fn the_faults_of_a_cell_s_task_and_act_are_given_with_the_act_it_names() {
    let source = edit(
        tiny(),
        "cells/plan.toml",
        "task = \"Write the plan from the request.\"\n",
        "",
    );
    let source = edit(
        source,
        "cells/review.toml",
        "kind = \"agent\"",
        "kind = \"agent\"\nact = \"merge\"",
    );
    let source = edit(
        source,
        "cells/merge.toml",
        "act = \"merge\"",
        "act = \"deploy\"\ntask = \"Merge it.\"",
    );
    let router = serve(&Shared::new(Ok(source)));
    assert_eq!(
        get_json(&router, "/api/v1/flows/shown").await,
        json!({
            "state": "faults",
            "faults": [
                { "file": "cells/plan.toml", "field": "task", "what": { "kind": "noTask" } },
                { "file": "cells/review.toml", "field": "act", "what": { "kind": "agentHasAct", "act": "merge" } },
                { "file": "cells/merge.toml", "field": "task", "what": { "kind": "engineHasTask" } },
                { "file": "cells/merge.toml", "field": "act", "what": { "kind": "unknownAct", "act": "deploy" } },
            ],
        })
    );

    let source = edit(tiny(), "cells/merge.toml", "act = \"merge\"\n", "");
    let router = serve(&Shared::new(Ok(source)));
    assert_eq!(
        get_json(&router, "/api/v1/flows/shown").await["faults"],
        json!([{ "file": "cells/merge.toml", "field": "act", "what": { "kind": "noAct" } }])
    );
}

#[tokio::test]
async fn a_test_of_what_stands_is_given_with_its_kind() {
    let source = edit(
        tiny(),
        "tests/may_merge.toml",
        "kind = \"all\"\nreads = [\"go\"]",
        "kind = \"none_standing\"\nreads = [\"go\", \"content\"]",
    );
    let source = edit(source, "tests/may_merge.toml", "is = \"yes\"", "is = \"no\"");
    // The review, whose content the test reads, is a judge: it holds its dialogue with the plan in the opinions.
    let source = edit(
        source,
        "cells/review.toml",
        "watches = [\"plan\"]",
        "watches = [\"plan\", \"opinions\"]",
    );
    let source = edit(
        source,
        "cells/review.toml",
        "plan = \"last_and_latest\"",
        "plan = \"last_and_latest\"\nopinions = \"all\"",
    );
    let source = edit(
        source,
        "cells/plan.toml",
        "outputs = [\"plan\"]",
        "outputs = [\"plan\", \"opinions\"]",
    );
    let router = serve(&Shared::new(Ok(source)));
    let answer = get_json(&router, "/api/v1/flows/shown").await;
    assert_eq!(
        answer["flow"]["tests"][0],
        json!({
            "name": "may_merge",
            "words": "The owner let the work merge",
            "file": "tests/may_merge.toml",
            "kind": "noneStanding",
            "reads": ["go", "content"],
            "is": "no",
        })
    );
}

#[tokio::test]
async fn a_test_of_content_is_given_with_its_kind_and_no_value() {
    let source = edit(
        tiny(),
        "tests/may_merge.toml",
        "kind = \"all\"\nreads = [\"go\"]\nis = \"yes\"",
        "kind = \"any_content\"\nreads = [\"go\", \"plan\"]",
    );
    let router = serve(&Shared::new(Ok(source)));
    let answer = get_json(&router, "/api/v1/flows/shown").await;
    assert_eq!(
        answer["flow"]["tests"][0],
        json!({
            "name": "may_merge",
            "words": "The owner let the work merge",
            "file": "tests/may_merge.toml",
            "kind": "anyContent",
            "reads": ["go", "plan"],
            "is": null,
        })
    );
}

#[tokio::test]
async fn a_definition_that_does_not_compile_is_given_as_its_faults_each_with_its_file_and_field() {
    let source = edit(
        tiny(),
        "cells/plan.toml",
        "[\"request\", \"opinions\"]",
        "[\"request\", \"opinions\", \"ghost\"]",
    );
    let source = edit(source, "flow.toml", "calls = 40", "calls = 0");
    let router = serve(&Shared::new(Ok(source)));
    assert_eq!(
        get_json(&router, "/api/v1/flows/shown").await,
        json!({
            "state": "faults",
            "faults": [
                {
                    "file": "flow.toml",
                    "field": "limits.calls",
                    "what": { "kind": "limitOutOfRange", "value": 0 },
                },
                {
                    "file": "cells/plan.toml",
                    "field": "watches[2]",
                    "what": { "kind": "noSuchBlock", "block": "ghost" },
                },
            ],
        })
    );
}

#[tokio::test]
async fn a_file_that_cannot_be_read_is_a_fault_of_the_whole_file_with_the_parser_s_words() {
    let mut source = tiny();
    source.cells.insert("review".to_string(), "title = ".to_string());
    let router = serve(&Shared::new(Ok(source)));
    let answer = get_json(&router, "/api/v1/flows/shown").await;
    let fault = &answer["faults"][0];
    assert_eq!(
        (&fault["file"], &fault["field"]),
        (&json!("cells/review.toml"), &json!(""))
    );
    assert_eq!(fault["what"]["kind"], "unreadable");
    assert!(
        fault["what"]["message"].as_str().is_some_and(|m| !m.is_empty()),
        "{fault}"
    );
}

#[tokio::test]
async fn a_directory_that_cannot_be_read_is_said_so_with_its_path() {
    let missing = std::env::temp_dir().join(format!("web-no-flow-{}", std::process::id()));
    let router = web::router(web::Flows::dirs(missing.clone(), Box::new(has)));
    let name = missing.file_name().unwrap().to_string_lossy().into_owned();
    let answer = get_json(&router, &format!("/api/v1/flows/{name}")).await;
    assert_eq!(answer["state"], "unreadable");
    let reason = answer["reason"].as_str().unwrap();
    assert!(reason.starts_with(&format!("{}: ", missing.display())), "{reason}");
}

#[tokio::test]
async fn a_directory_is_read_again_for_each_request_so_that_an_edit_shows() {
    let dir = std::env::temp_dir().join(format!("web-flow-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let write = |source: &flow::Source| {
        for (path, text) in source.files() {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    };
    write(&tiny());
    let router = web::router(web::Flows::dirs(PathBuf::from(&dir), Box::new(has)));
    let path = format!("/api/v1/flows/{}", dir.file_name().unwrap().to_string_lossy());
    assert_eq!(get_json(&router, &path).await["flow"]["name"], "tiny");
    write(&edit(tiny(), "flow.toml", "name = \"tiny\"", "name = \"small\""));
    let answer = get_json(&router, &path).await;
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(answer["flow"]["name"], "small");
}

#[tokio::test]
async fn what_the_reader_gives_is_read_again_for_each_request() {
    let shown = Shared::new(Ok(tiny()));
    let router = serve(&shown);
    assert_eq!(get_json(&router, "/api/v1/flows/shown").await["state"], "compiled");
    shown.set(Err("gone".to_string()));
    assert_eq!(
        get_json(&router, "/api/v1/flows/shown").await,
        json!({ "state": "unreadable", "reason": "gone" })
    );
}

/// The interface over this definition, as an engine that started with `installed` runs beside the page.
fn serve_beside_an_engine(shown: &Shared, installed: Option<std::sync::Arc<flow::Compiled>>) -> axum::Router {
    web::router(web::Flows(vec![web::Offered {
        name: SHOWN.to_string(),
        shown: shown.read(),
        has: Box::new(has),
        alike: web::given::Alike::default(),
        installed,
    }]))
}

/// The small flow, as it is written in `tiny`, as an engine that started with it holds it.
fn tiny_s_flow() -> std::sync::Arc<flow::Compiled> {
    std::sync::Arc::new(flow::compile(&tiny(), &has(&tiny())).unwrap())
}

/// The version an engine that started with the small flow, as it is written in `tiny`, runs it by.
fn tiny_s_version() -> String {
    web::installed_version(&tiny_s_flow())
}

// An engine runs beside the page: the answer names the version it runs, and says whether the files read now make it.
// The same files say so, and files that differ say so, each by the digest of the files read, so that neither is said
// for the other.
#[tokio::test]
async fn files_that_make_the_version_the_engine_runs_are_said_to_be_the_same() {
    let router = serve_beside_an_engine(&Shared::new(Ok(tiny())), Some(tiny_s_flow()));
    let answer = get_json(&router, "/api/v1/flows/shown").await;
    assert_eq!(
        answer["installed"],
        json!({ "version": tiny_s_version(), "same": true })
    );
    assert_eq!(answer["state"], "compiled");
}

#[tokio::test]
async fn the_flow_page_compares_the_same_compatibility_words_as_installation() {
    let mut legacy = tiny();
    let old_waits = include_str!("../../../../../flow/agents/waits.toml")
        .lines()
        .filter(|line| !line.starts_with("owner_wait_changed = "))
        .map(|line| format!("{line}\n"))
        .collect();
    legacy.files.insert(flow::waits_file(), old_waits);
    let mut installing = legacy.clone();
    flow::agents::keep_owner_wait_compatibility(&mut installing).unwrap();
    assert_ne!(legacy, installing);
    let installed = std::sync::Arc::new(flow::compile(&installing, &has(&installing)).unwrap());
    let shown = Shared::new(Ok(legacy.clone()));
    let router = serve_beside_an_engine(&shown, Some(installed));
    let path = "/api/v1/flows/shown";
    assert_eq!(get_json(&router, path).await["installed"]["same"], true);

    shown.set(Ok(edit(legacy, "flow.toml", "runs = 3", "runs = 4")));
    let edited = get_json(&router, path).await;
    assert_eq!(edited["installed"]["same"], false);
    assert_eq!(edited["flow"]["limits"]["runs"], 4);
}

#[tokio::test]
async fn files_edited_since_the_engine_started_are_said_to_differ_and_still_shown() {
    let edited = edit(tiny(), "flow.toml", "runs = 3", "runs = 4");
    let router = serve_beside_an_engine(&Shared::new(Ok(edited)), Some(tiny_s_flow()));
    let answer = get_json(&router, "/api/v1/flows/shown").await;
    assert_eq!(
        answer["installed"],
        json!({ "version": tiny_s_version(), "same": false })
    );
    assert_eq!(answer["state"], "compiled");
    assert_eq!(answer["flow"]["limits"]["runs"], 4);
}

#[tokio::test]
async fn the_version_the_engine_runs_is_said_whatever_the_files_read_now_are() {
    let mut broken = tiny();
    broken.cells.insert("review".to_string(), "title = ".to_string());
    let installed = Some(tiny_s_flow());
    let faults = get_json(
        &serve_beside_an_engine(&Shared::new(Ok(broken)), installed.clone()),
        "/api/v1/flows/shown",
    )
    .await;
    assert_eq!(faults["state"], "faults");
    assert_eq!(
        faults["installed"],
        json!({ "version": tiny_s_version(), "same": false })
    );
    // Files that cannot be read are not said to be the same or to differ.
    let gone = get_json(
        &serve_beside_an_engine(&Shared::new(Err("gone".to_string())), installed),
        "/api/v1/flows/shown",
    )
    .await;
    assert_eq!(
        gone,
        json!({ "state": "unreadable", "reason": "gone", "installed": { "version": tiny_s_version(), "same": null } })
    );
}

#[tokio::test]
async fn where_no_engine_runs_beside_the_page_no_version_is_said() {
    let router = serve(&Shared::new(Ok(tiny())));
    let answer = get_json(&router, "/api/v1/flows/shown").await;
    assert_eq!(answer["state"], "compiled");
    assert!(answer.get("installed").is_none(), "{answer}");
}

// The engine keeps each of its flows by a version of its own, which the page says of that flow and no other.
#[test]
fn the_version_of_a_flow_is_that_of_its_own_files() {
    let compile = |name: &str| {
        let source = edit(tiny(), "flow.toml", "name = \"tiny\"", &format!("name = \"{name}\""));
        flow::compile(&source, &has(&source)).unwrap()
    };
    let (tiny_flow, another) = (compile("tiny"), compile("another"));
    assert_ne!(web::installed_version(&tiny_flow), web::installed_version(&another));
    assert_eq!(
        web::installed_version(&tiny_flow),
        web::installed_version(&compile("tiny"))
    );
}

/// A TOML file of the engineer flow, as written.
fn engineer_file(path: &str) -> toml::Table {
    let at = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../flow/engineer")
        .join(path);
    toml::from_str(&std::fs::read_to_string(&at).unwrap()).unwrap()
}

/// The strings of a list a TOML table holds under this key; none where it holds none.
fn written(table: &toml::Table, key: &str) -> Vec<String> {
    (table.get(key).and_then(|v| v.as_array()).into_iter().flatten())
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

/// The strings of a table a TOML table holds under this key, by their keys; none where it holds none.
fn by_name(table: &toml::Table, key: &str) -> BTreeMap<String, String> {
    (table.get(key).and_then(|v| v.as_table()).into_iter().flatten())
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string()))
        .collect()
}

/// The strings of a JSON list.
fn names_of(list: &Value) -> Vec<String> {
    (list.as_array().unwrap().iter())
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

// What every cell of the repository's engineer flow watches and reads, and what every agent cell is given alike, are
// given as the files write them (principle definitions-shown-as-written): each name as written, a group's with its
// blocks as `flow.toml` names them, a name with `{each}` with the datum of each cell that has one, and each block a
// cell is given by the list that gives it, what every agent cell reads first and none of it a block the cell's own file
// names.
#[tokio::test]
async fn the_engineer_flow_s_cells_are_given_as_their_files_write_what_they_watch_and_read() {
    let answer = get_json(&the_engineer_s_flow(), "/api/v1/flows/engineer").await;
    let flow = &answer["flow"];
    let file = engineer_file("flow.toml");
    let groups: BTreeMap<String, Vec<String>> = (file["groups"].as_table().unwrap().iter())
        .map(|(name, blocks)| {
            (
                name.clone(),
                (blocks.as_array().unwrap().iter())
                    .map(|b| b.as_str().unwrap().to_string())
                    .collect(),
            )
        })
        .collect();
    let order = written(&file, "order");
    let cells: Vec<(String, toml::Table)> = order
        .iter()
        .map(|id| (id.clone(), engineer_file(&format!("cells/{id}.toml"))))
        .collect();
    // The blocks a name a cell writes stands for: a group's, or the datum alone.
    let blocks_of = |name: &str| groups.get(name).cloned().unwrap_or_else(|| vec![name.to_string()]);
    // The blocks a name of what every agent cell takes stands for: with `{each}`, the datum of each cell, in the order
    // of the walk, that some cell's file names.
    let named_anywhere = |block: &str| {
        (cells.iter()).any(|(_, f)| {
            ["watches", "reads", "outputs"]
                .iter()
                .any(|k| written(f, k).iter().any(|n| n == block))
        })
    };
    let every_blocks = |name: &str| -> Vec<String> {
        match name.contains("{each}") {
            true => (order.iter())
                .map(|id| name.replace("{each}", &id.to_lowercase()))
                .filter(|block| named_anywhere(block))
                .collect(),
            false => vec![name.to_string()],
        }
    };
    let every = file["every_agent"].as_table().unwrap();
    let taken: Value = Value::Array(
        (written(every, "reads").iter())
            .map(|name| json!({ "name": name, "blocks": every_blocks(name) }))
            .collect(),
    );
    let kinds: BTreeMap<String, String> = by_name(every, "kinds");
    assert_eq!(
        flow["everyAgent"],
        json!({ "reads": taken, "kinds": kinds_json(&kinds) })
    );

    let every_read: Vec<String> = written(every, "reads").iter().flat_map(|n| every_blocks(n)).collect();
    for ((id, own), cell) in cells.iter().zip(flow["cells"].as_array().unwrap()) {
        assert_eq!(cell["id"], json!(id));
        let agent = cell["kind"] == json!("agent");
        let does = by_name(own, "do");
        let mine: Vec<String> = ["reads", "watches"]
            .iter()
            .flat_map(|k| written(own, k))
            .flat_map(|n| blocks_of(&n))
            .collect();
        // What runs it: what its own file watches, each with what its file says to do.
        let mut watches: Vec<Value> = Vec::new();
        for name in written(own, "watches") {
            watches.push(json!({ "name": name, "blocks": blocks_of(&name), "do": does.get(&name) }));
        }
        let reads: Vec<Value> = (written(own, "reads").iter())
            .map(|name| json!({ "name": name, "blocks": blocks_of(name) }))
            .collect();
        assert_eq!(cell["watches"], json!(watches), "{id}");
        assert_eq!(cell["reads"], json!(reads), "{id}");
        // What it is given, by list: what every agent cell reads that its own file does not name, then what it reads,
        // then what it watches, each name's blocks in order; nothing for an engine's cell.
        let lists: Vec<(String, String)> = (cell["given"].as_array().unwrap().iter())
            .map(|g| {
                (
                    g["block"].as_str().unwrap().to_string(),
                    g["list"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        let mut expected: Vec<(String, String)> = Vec::new();
        if agent {
            for block in every_read.iter().filter(|b| !mine.contains(b)) {
                expected.push((block.clone(), "every_agent".to_string()));
            }
            for list in ["reads", "watches"] {
                for block in written(own, list).iter().flat_map(|n| blocks_of(n)) {
                    expected.push((block, list.to_string()));
                }
            }
        }
        assert_eq!(lists, expected, "{id}");
        assert_eq!(names_of(&cell["outputs"]), written(own, "outputs"), "{id}");
    }
}

/// The kinds of what every agent cell takes as the page reads them, by the name written.
fn kinds_json(kinds: &BTreeMap<String, String>) -> Value {
    let page = |kind: &str| match kind {
        "latest" => "latest",
        "last_and_latest" => "lastAndLatest",
        "all" => "all",
        other => panic!("no kind {other}"),
    };
    Value::Object(
        kinds
            .iter()
            .map(|(name, kind)| (name.clone(), json!(page(kind))))
            .collect(),
    )
}

// The page's tests of the flowchart read the engineer flow from a copy of what this route gives for it
// (`client/src/graph/engineer-flow.json`), so that what the chart draws of the real flow is known. The copy must be
// what the route gives now: kept from an earlier flow, those tests would test a flow that is not there. It is kept in
// the form `wf-agents flow definition` writes it in, which is [`web::definition_copy`]: a work that changes the flow's
// words writes the copy with that command, and where the program that runs it is older than the work's code, the
// failure says the lines to change.

/// What the copy must hold: the route's body, one value to a line, its keys in order of their names, and a line break
/// at the end.
fn the_copy_wanted(body: &[u8]) -> String {
    let value: Value = serde_json::from_slice(body).expect("the route's body is JSON");
    let mut text = serde_json::to_string_pretty(&value).expect("the value is written");
    text.push('\n');
    text
}

/// The lines of `kept` that are not those of `wanted` and the lines that take their place, as `git diff` tells them with
/// two lines around each change, from the first hunk on; none where the texts are the same. It starts a process only
/// where the texts differ: the difference of two texts is what git computes, and a library for it would be one more
/// dependency of the workspace (root manifest, the crate `third-party` and the lock) for the failure of one test.
fn lines_to_change(kept: &str, wanted: &str) -> Option<String> {
    if kept == wanted {
        return None;
    }
    let dir = tempfile::tempdir().expect("a directory");
    let (kept_at, wanted_at) = (dir.path().join("kept"), dir.path().join("wanted"));
    std::fs::write(&kept_at, kept).expect("the kept text is written");
    std::fs::write(&wanted_at, wanted).expect("the wanted text is written");
    let out = std::process::Command::new("git")
        .args(["diff", "--no-index", "--no-color", "--no-ext-diff", "--unified=2"])
        .arg(&kept_at)
        .arg(&wanted_at)
        .output()
        .expect("git starts");
    // Exit status 1 is `git diff --no-index` saying the files differ.
    assert!(
        out.status.code() == Some(1),
        "git diff --no-index failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let said = String::from_utf8_lossy(&out.stdout);
    Some(
        said.lines()
            .skip_while(|l| !l.starts_with("@@"))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// What the failure of the copy says: how to write it, then the lines that change where it is written by hand.
fn stale_copy_report(kept: &str, wanted: &str) -> Option<String> {
    let lines = lines_to_change(kept, wanted)?;
    Some(format!(
        "client/src/graph/engineer-flow.json is not what the route gives for flow/engineer. Write it with `wf-agents \
         flow definition flow/engineer client/src/graph/engineer-flow.json`. Where that program is older than this \
         commit's code it writes the old text: change the file by hand instead, so that its lines are those marked + \
         below and no line marked - is left (a line that begins with + or - stands in the file without it):\n{lines}"
    ))
}

#[tokio::test]
async fn the_page_s_copy_of_the_engineer_flow_is_what_the_route_gives_for_it() {
    let (status, _, body) = ask(&the_engineer_s_flow(), Method::GET, "/api/v1/flows/engineer").await;
    assert_eq!(status, StatusCode::OK);
    let wanted = the_copy_wanted(&body);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer");
    let source = flow::read(&dir).expect("the engineer flow is read");
    let compiled = flow::compile(&source, &the_engine_s(&source)).expect("the engineer flow compiles");
    assert!(
        web::definition_copy(&compiled).expect("the copy is made") == wanted,
        "the command's text is not the route's body"
    );
    let copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../client/src/graph/engineer-flow.json");
    let kept = std::fs::read_to_string(&copy).unwrap();
    if let Some(report) = stale_copy_report(&kept, &wanted) {
        panic!("{report}");
    }
}

// The copy's failure gives the lines that differ and none of those between two changes: two texts that differ at two
// places far apart give the two places, each with its two lines around it, not the lines in between. Fails where the
// whole text is given or the lines between the changes are.
#[test]
fn the_report_of_a_stale_copy_gives_only_the_lines_that_differ() {
    let line = |n: usize| format!("  \"line {n}\": {n},\n");
    let text = |changed: &[usize]| {
        (1..=60)
            .map(|n| {
                if changed.contains(&n) {
                    format!("  \"line {n}\": 0,\n")
                } else {
                    line(n)
                }
            })
            .collect::<String>()
    };
    let (kept, wanted) = (text(&[]), text(&[3, 57]));
    let report = lines_to_change(&kept, &wanted).expect("the texts differ");
    for n in [3, 57] {
        assert!(report.contains(&format!("-  \"line {n}\": {n},")), "{report}");
        assert!(report.contains(&format!("+  \"line {n}\": 0,")), "{report}");
    }
    assert!(!report.contains("\"line 30\""), "{report}");
    assert!(lines_to_change(&kept, &kept).is_none());
}

// A change of one word in one cell's task, in the route's body of the real flow, is told in a few lines, not as the
// whole of a body that is over ninety thousand characters. Fails where the failure holds more of the text than the
// lines that changed.
#[tokio::test]
async fn a_one_word_change_in_a_cell_s_task_makes_a_report_of_a_few_lines() {
    let (_, _, body) = ask(&the_engineer_s_flow(), Method::GET, "/api/v1/flows/engineer").await;
    let wanted = the_copy_wanted(&body);
    let mut kept: Value = serde_json::from_slice(&body).unwrap();
    let cell = kept["flow"]["cells"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|c| c["task"].is_string())
        .expect("a cell with a task");
    let task = cell["task"].as_str().unwrap().replacen("the", "thy", 1);
    cell["task"] = json!(task);
    let kept = the_copy_wanted(&serde_json::to_vec(&kept).unwrap());
    let report = stale_copy_report(&kept, &wanted).expect("the texts differ");
    assert!(body.len() > 90_000, "the body is {} bytes", body.len());
    assert!(report.len() < 4_000, "the report is {} characters", report.len());
    assert!(report.starts_with("client/src/graph/engineer-flow.json is not what the route gives"));
    assert!(report.contains("wf-agents flow definition flow/engineer"), "{report}");
    assert!(report.contains("@@"), "{report}");
    assert!(report.contains("+        \"task\": \""), "{report}");
}
