//! `GET /api/v1/flows/{name}/given`: what an agent is sent as the engine enters each agent's cell of the definition shown, part
//! by part, read from the definition and from what the engine says to every agent beside the flows.

use std::path::Path;

use serde_json::json;
use web::given::Alike;
use web::view::InputKind;
use web::{Flows, Offered};

use crate::routes::{SHOWN, Shared, get_json, has, serve, tiny};

/// The interface over the small flow, with what every agent is sent read from the repository's own files beside its
/// flows.
fn beside_the_repository_s_flows() -> axum::Router {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    web::router(Flows(vec![Offered {
        name: SHOWN.to_string(),
        shown: Shared::new(Ok(tiny())).read(),
        has: Box::new(has),
        alike: Alike {
            root: Some(root),
            flow: None,
            project: None,
        },
        installed: None,
    }]))
}

#[tokio::test]
async fn where_the_page_was_not_told_where_the_flows_are_nothing_is_read() {
    let router = serve(&Shared::new(Ok(tiny())));
    assert_eq!(
        get_json(&router, "/api/v1/flows/shown/given").await["state"],
        json!("unreadable")
    );
}

#[tokio::test]
async fn each_agent_s_cell_is_given_its_parts_in_the_order_sent_and_each_act_what_it_writes() {
    let given = get_json(&beside_the_repository_s_flows(), "/api/v1/flows/shown/given").await;
    assert_eq!(given["state"], json!("compiled"), "{given}");
    let cells = given["cells"].as_object().expect("the cells");
    assert_eq!(cells.keys().collect::<Vec<_>>(), ["plan", "review"]);
    let plan = given["cells"]["plan"].as_array().expect("the plan's parts");
    // The program's own part, then the form, given with every call, in its parts: the engine's fields and the blocks
    // of the line, the small flow naming no tool; then the system prompt and the message.
    let head: Vec<(&serde_json::Value, &serde_json::Value)> =
        plan[..3].iter().map(|p| (&p["name"], &p["carried"])).collect();
    assert_eq!(
        head,
        [
            (&json!("program"), &json!("program")),
            (&json!("form"), &json!("call")),
            (&json!("outputs"), &json!("call")),
        ]
    );
    assert_eq!(plan[3]["carried"], json!("system"));
    assert_eq!(
        plan[1]["source"],
        json!("flow/agents/return/return.toml, flow/agents/return/fields/")
    );
    let task = plan.iter().find(|p| p["what"] == json!("task")).expect("the task");
    assert_eq!(task["carried"], json!("message"));
    // The merge is an act of the engine's: what it writes is read from its file beside the flows, key by key.
    assert_eq!(given["acts"]["merge"]["source"], json!("flow/agents/acts/merge.toml"));
    assert_eq!(given["acts"]["merge"]["words"][0][0], json!("text"));
}

// Where the page was told the flows' directory and not the flow's own, a file of the flow is named as the flow names it,
// from its directory, and not by a directory made up with no name. Fails where the source reads `flow//...`.
#[tokio::test]
async fn where_the_flows_directory_is_not_known_a_file_of_the_flow_is_named_as_the_flow_names_it() {
    let given = get_json(&beside_the_repository_s_flows(), "/api/v1/flows/shown/given").await;
    let plan = given["cells"]["plan"].as_array().expect("the plan's parts");
    let task = plan.iter().find(|p| p["what"] == json!("task")).expect("the task");
    let source = task["source"].as_str().expect("a source");
    assert!(!source.contains("//"), "{source}");
}

// A directory with no final name names no flow, and is not given the empty name. Fails where `dirs` gives a flow of no
// name. Nothing is run.
#[test]
#[should_panic(expected = "names no flow")]
fn a_directory_with_no_final_name_names_no_flow() {
    let _ = Flows::dirs(Path::new("/").to_path_buf(), Box::new(the_engine_s));
}

/// What the engine has, by name, for the repository's own flows, as `wf-agents` compiles them
/// (`crates/wf-agents/src/main.rs`).
pub(crate) fn the_engine_s(_: &flow::Source) -> flow::Has {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    flow::Has {
        sources: names(&[
            "completion_hold",
            "reach_declaration",
            "answer",
            "asked",
            "dependencies",
            "handed_in",
            "main",
            "start",
            "running",
            "head",
            "test_times",
            "expected_files",
            "protected_reasons",
            "ahead",
            "precheck",
            "lot",
            "merge_mode",
            "batch_return",
            "merge_first",
            "fork_runs",
            "test_runs",
            "tree",
            "conversation",
            "words",
        ]),
        acts: names(&[
            "start",
            "check",
            "mergeable",
            "enter",
            "reach",
            "ahead",
            "precheck",
            "landable",
            "merge",
            "deliver",
            "prepare_completion",
            "check_completion",
            "complete_unchanged",
        ]),
        tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
        system: names(&["guide", "constitution", "tree_rules", "how_you_work_here"]),
        ..Default::default()
    }
}

/// The interface over the engineer's flow as the repository defines it, served as `wf-agents flow page` serves it.
pub(crate) fn the_engineer_s_flow() -> axum::Router {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/engineer");
    web::router(Flows::dirs(dir, Box::new(the_engine_s)))
}

/// The text of a part's pieces, a place to fill in a run kept as `{name}`.
fn text_of(part: &serde_json::Value) -> String {
    let pieces = part["pieces"].as_array().expect("the part's pieces");
    (pieces.iter())
        .map(|p| match p["piece"].as_str() {
            Some("slot") => format!("{{{}}}", p["name"].as_str().unwrap()),
            _ => p["text"].as_str().unwrap().to_string(),
        })
        .collect()
}

/// The names in a JSON list.
fn strings(list: &serde_json::Value) -> Vec<String> {
    let items = list.as_array().expect("a list");
    items.iter().map(|v| v.as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn the_page_served_alone_reads_what_an_agent_is_sent_from_beside_the_flow_it_shows() {
    let given = get_json(&the_engineer_s_flow(), "/api/v1/flows/engineer/given").await;
    assert_eq!(given["state"], json!("compiled"), "{given}");
    for (cell, act) in [("I3", "prepare_completion"), ("M1", "check_completion")] {
        assert_eq!(
            given["acts"][cell]["source"],
            json!(format!("flow/agents/acts/{act}.toml"))
        );
        assert_eq!(given["acts"][cell]["words"][0][0], json!("text"));
    }
    assert!(given["cells"]["I1"].as_array().is_some_and(|parts| !parts.is_empty()));
}

/// The repository's flows and what is beside them, copied into a directory of the test's own.
fn copied() -> tempfile::TempDir {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let path = entry.unwrap().path();
            let to = to.join(path.file_name().unwrap());
            if path.is_dir() {
                copy(&path, &to);
            } else {
                std::fs::copy(&path, &to).unwrap();
            }
        }
    }
    let dir = tempfile::TempDir::new().unwrap();
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow"), dir.path());
    dir
}

#[tokio::test]
async fn a_name_a_text_sent_gives_between_backticks_that_nothing_defines_is_said_with_its_file() {
    let dir = copied();
    let rules = dir.path().join("agents/rules/general.md");
    let text = std::fs::read_to_string(&rules).unwrap();
    std::fs::write(&rules, format!("{text}\nMind `no_such_thing`.\n")).unwrap();
    let router = web::router(Flows::dirs(dir.path().join("engineer"), Box::new(the_engine_s)));
    let given = get_json(&router, "/api/v1/flows/engineer/given").await;
    let unknown = given["unknown"].as_array().expect("the unknown names");
    let said = (unknown.iter())
        .find(|u| u["name"] == json!("no_such_thing"))
        .expect("the name is said");
    let source = said["source"].as_str().unwrap();
    assert!(source.ends_with("/agents/rules/general.md"), "{source}");
    // A name the flow defines is not said: each block and each tool of the flow, what a tool's file defines for its
    // result, and the settings the texts name.
    for known in [
        "background",
        "query",
        "rows",
        "cut",
        "count",
        "rest",
        "bytes",
        "trimmed",
        "substr",
        "owner.language",
        "agents.subagents.most",
    ] {
        assert!(!unknown.iter().any(|u| u["name"] == json!(known)), "{known}");
    }
}

// The names of the project's own settings and the project's files are the project's declaration's to say. Where the page
// has no declaration it checks neither and says so with why, so that what it did not check does not look checked; where
// it has one, it checks them all and says nothing.
#[tokio::test]
async fn where_no_declaration_was_read_the_page_checks_no_project_setting_and_says_so_with_why() {
    let dir = copied();
    let rules = dir.path().join("agents/rules/general.md");
    let text = std::fs::read_to_string(&rules).unwrap();
    std::fs::write(&rules, format!("{text}\nMind `project.no_such_setting`.\n")).unwrap();
    let given_with = |project: Option<&Path>| {
        let mut flows = Flows::dirs(dir.path().join("engineer"), Box::new(the_engine_s));
        flows.0[0].alike.project = project.map(Path::to_path_buf);
        let router = web::router(flows);
        async move { get_json(&router, "/api/v1/flows/engineer/given").await }
    };
    let named = |given: &serde_json::Value| -> Vec<String> {
        let unknown = given["unknown"].as_array().expect("the unknown names");
        unknown
            .iter()
            .map(|u| u["name"].as_str().unwrap().to_string())
            .collect()
    };
    // No checkout of the project: nothing says what its settings are, and the page says it checked none.
    let given = given_with(None).await;
    let said = given["unchecked"].as_str().expect("what was not checked is said");
    assert!(
        said.contains("were not checked") && said.contains("no declaration of the project was read"),
        "{said}"
    );
    assert!(said.contains("no checkout of the project"), "{said}");
    assert!(
        !named(&given).iter().any(|n| n.starts_with("project.")),
        "{:?}",
        named(&given)
    );
    // A checkout that holds no declaration: the page says which file it looked for.
    let empty = tempfile::TempDir::new().unwrap();
    let given = given_with(Some(empty.path())).await;
    let said = given["unchecked"].as_str().expect("what was not checked is said");
    assert!(said.contains("wf-agents.toml"), "{said}");
    assert!(
        !named(&given).iter().any(|n| n.starts_with("project.")),
        "{:?}",
        named(&given)
    );
    // A checkout that holds the repository's own declaration: everything is checked, and a name it does not define is
    // said.
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let given = given_with(Some(&repository)).await;
    assert_eq!(given["unchecked"], json!(null), "{given}");
    let names = named(&given);
    assert!(
        names.iter().any(|entry| entry == "project.no_such_setting"),
        "{names:?}"
    );
    assert!(!names.iter().any(|entry| entry == "project.research"), "{names:?}");
}

#[tokio::test]
async fn a_name_counts_as_defined_only_where_a_tool_s_file_lists_it_in_defines() {
    let dir = copied();
    let file = dir.path().join("agents/tools/query.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let line = text
        .lines()
        .find(|l| l.starts_with("defines = "))
        .expect("the file lists what it defines");
    let given_of = |dir: &Path| {
        let router = web::router(Flows::dirs(dir.join("engineer"), Box::new(the_engine_s)));
        async move { get_json(&router, "/api/v1/flows/engineer/given").await }
    };
    let listed = |given: &serde_json::Value, name: &str| {
        (given["unknown"].as_array().expect("the unknown names").iter())
            .find(|u| u["name"] == json!(name))
            .cloned()
    };
    // Where the file lists none, the names its words use that nothing else defines are said, with the file of the
    // words they are in.
    std::fs::write(&file, text.replace(line, "")).unwrap();
    let given = given_of(dir.path()).await;
    for name in ["cut", "substr"] {
        let said = listed(&given, name).unwrap_or_else(|| panic!("{name} is said"));
        assert!(
            said["source"].as_str().unwrap().ends_with("/agents/return/return.toml"),
            "{said}"
        );
    }
    // A name it lists defines itself and no other.
    std::fs::write(&file, text.replace(line, "defines = [\"cut\"]")).unwrap();
    let given = given_of(dir.path()).await;
    assert!(listed(&given, "cut").is_none());
    assert!(listed(&given, "substr").is_some());
    // The page shows the key as the file writes it.
    let words = given["toolFiles"]["query"]["words"]
        .as_array()
        .expect("the tool's words");
    let shown = words
        .iter()
        .find(|w| w[0] == json!("defines"))
        .expect("the tool's `defines`");
    assert!(shown[1][0]["text"].as_str().unwrap().contains("cut"), "{shown}");
}

#[tokio::test]
async fn each_agent_cell_of_the_repository_s_flow_is_sent_what_its_file_and_the_files_beside_the_flows_say() {
    let router = the_engineer_s_flow();
    let given = get_json(&router, "/api/v1/flows/engineer/given").await;
    let definition = get_json(&router, "/api/v1/flows/engineer").await;
    assert_eq!(definition["state"], json!("compiled"), "{definition}");
    let flow = &definition["flow"];
    let agents: Vec<&serde_json::Value> = (flow["cells"].as_array().unwrap().iter())
        .filter(|c| c["kind"] == json!("agent"))
        .collect();
    assert!(!agents.is_empty());
    for cell in agents {
        let id = cell["id"].as_str().unwrap();
        let parts = given["cells"][id]
            .as_array()
            .unwrap_or_else(|| panic!("the parts of {id}"));
        let named = |what: &str, name: &str| {
            (parts.iter())
                .find(|p| p["what"] == json!(what) && p["name"] == json!(name))
                .unwrap_or_else(|| panic!("{id}: no part {what} {name}"))
        };
        // The form's parts: the engine's fields, in the kind that does the cell's work; the cell's own tools, in the
        // kind that asks for them; and among the blocks of its line, each it writes, with its own file and its cell's.
        let part = |name: &str| -> serde_json::Value {
            serde_json::from_str(&text_of(named("form", name))).expect("the part of the form is JSON")
        };
        let fields = part("form");
        let tools = strings(&cell["tools"]);
        assert!(!tools.is_empty(), "{id}: the flow gives its agent cells tools");
        let asked = part("tools")["properties"].as_object().expect("the tools").clone();
        for tool in &tools {
            assert!(asked.contains_key(tool), "{id}: the form lacks the tool {tool}");
        }
        let outcome = fields["properties"]["outcome"]["properties"]
            .as_object()
            .expect("the outcome");
        assert!(outcome.contains_key("outputs"), "{id}: the outcome holds the blocks");
        let blocks = part("outputs")["properties"].as_object().expect("the blocks").clone();
        let files = named("form", "outputs")["source"].as_str().unwrap().to_string();
        assert!(
            files.contains(&format!("flow/engineer/cells/{id}.toml")),
            "{id}: {files}"
        );
        for block in strings(&cell["outputs"]) {
            assert!(blocks.contains_key(&block), "{id}: the form lacks the block {block}");
        }
        // How it returns tells each of its tools in the words of the tool's file.
        let told = text_of(named("system", "how_you_return"));
        for tool in &tools {
            let words = given["toolFiles"][tool]["words"].as_array().expect("the tool's words");
            let said = words
                .iter()
                .find(|w| w[0] == json!("words"))
                .expect("the tool's `words`");
            let first = said[1][0]["text"].as_str().unwrap().trim().lines().next().unwrap();
            assert!(told.contains(first), "{id}: how it returns lacks the words of {tool}");
        }
        // What it returns names each block it writes as a block.
        let outputs = (parts.iter())
            .find(|p| p["what"] == json!("outputs"))
            .expect("what it returns");
        let outputs = text_of(outputs);
        for block in strings(&cell["outputs"]).iter() {
            assert!(
                outputs.contains(&format!("`{block}`")),
                "{id}: what it returns lacks {block}"
            );
        }
        // What is new to it has a line for each datum or group it watches, by its name, which names it.
        let lines = named("message", "new")["items"]
            .as_array()
            .expect("the lines of what is new");
        for watched in cell["watches"].as_array().unwrap() {
            let name = watched["name"].as_str().unwrap();
            let line = lines.iter().find(|l| l[0] == json!(name));
            let pieces = line.unwrap_or_else(|| panic!("{id}: what runs it lacks {name}"));
            assert!(text_of(&json!({ "pieces": pieces[1] })).contains(name), "{id}: {name}");
        }
        // The rules of what its return holds, from the file whose words tell them, name each block it hands in every
        // time; the implementation, held to no rule, is told none.
        let rules = (parts.iter()).find(|p| p["what"] == json!("message") && p["name"] == json!("hands_in"));
        let must_write = strings(&cell["mustWrite"]);
        if let Some(rules) = rules {
            assert_eq!(rules["source"], json!("flow/agents/return/return.toml"), "{id}");
            for block in &must_write {
                let line = format!("`{block}` (hand it in every time)");
                assert!(text_of(rules).contains(&line), "{id}: the rules lack {block}");
            }
        }
        assert!(rules.is_some() || must_write.is_empty(), "{id}: no rules are told");
        assert!(rules.is_none() || id != "I1", "{id}: rules are told");
        // Each datum of its context, in the order it names them, in the kind it gives it in: a block it writes is one only
        // where its file reads or watches it (design document `data-and-context`, 21).
        let inputs: Vec<&serde_json::Value> = parts.iter().filter(|p| p["what"] == json!("input")).collect();
        let given = cell["given"].as_array().unwrap();
        assert_eq!(inputs.len(), given.len(), "{id}: one part for each datum it is given");
        for (part, given) in inputs.iter().zip(given) {
            let block = given["block"].as_str().expect("the datum's name");
            assert_eq!(part["block"], json!(block), "{id}");
            let kind = match serde_json::from_value(given["kind"].clone()).expect("the definition's input kind") {
                InputKind::Latest => "latest".to_string(),
                InputKind::LastAndLatest => "last_and_latest".to_string(),
                InputKind::All => "all".to_string(),
                InputKind::LatestEntries(count) => format!("latest_entries = {count}"),
                InputKind::NewEntries(count) => format!("new_entries = {count}"),
                InputKind::OpenAndNewlyAnswered => "open_and_newly_answered".to_string(),
                InputKind::OpenAndAnswered => "open_and_answered".to_string(),
            };
            assert_eq!(part["kind"], json!(kind), "{id}: {block}");
            assert!(!text_of(part).is_empty(), "{id}: {block} is sent no words");
        }
        // Its task, from its own file, or the file it is written in.
        let task = (parts.iter()).find(|p| p["what"] == json!("task")).expect("the task");
        let source = match cell["taskFile"].as_str() {
            Some(file) => format!("flow/engineer/{file}"),
            None => format!("flow/engineer/cells/{id}.toml"),
        };
        assert_eq!(task["source"], json!(source), "{id}");
        assert!(!text_of(task).is_empty(), "{id}: no task is sent");
    }
}

#[tokio::test]
async fn the_form_each_cell_is_shown_is_the_one_the_engine_gives_the_program_for_its_line() {
    let given = get_json(&beside_the_repository_s_flows(), "/api/v1/flows/shown/given").await;
    let beside = repo_flows::beside();
    let compiled = flow::compile(&tiny(), &has(&tiny())).expect("the small flow compiles");
    for (cell, parts) in given["cells"].as_object().expect("the cells") {
        let line = (compiled.cells.iter())
            .find(|c| c.id.as_str() == cell)
            .and_then(|c| c.line.clone())
            .expect("an agent's cell has a line");
        let made = flow::form::parts(&compiled, &beside, &line).expect("the form is made");
        let shown: Vec<(&serde_json::Value, &serde_json::Value)> = (parts.as_array().expect("its parts").iter())
            .filter(|p| p["what"] == json!("form"))
            .map(|p| (&p["name"], &p["pieces"]))
            .collect();
        let text = |text: &str| json!([{ "piece": "text", "text": text }]);
        let blocks = made.blocks.as_deref().expect("the form has outputs");
        assert_eq!(
            shown,
            [
                (&json!("form"), &text(&made.fields)),
                (&json!("outputs"), &text(blocks)),
            ],
            "{cell}"
        );
        assert_eq!(made.tools, None, "the small flow names no tool");
    }
}

/// The small flow with the repository's own files beside the flows kept in its files, as a flow read from a directory
/// has them, `edit` changing one of them by its path from the directory that holds the flows.
fn tiny_with_the_files_beside_the_flows(
    edit: impl FnOnce(&mut std::collections::BTreeMap<String, String>),
) -> flow::Compiled {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    let mut held = flow::agents::read_files(&root).expect("the files beside the flows");
    edit(&mut held);
    let mut source = tiny();
    source
        .files
        .extend(held.into_iter().map(|(path, text)| (format!("../{path}"), text)));
    flow::compile(&source, &has(&source)).expect("the flow compiles")
}

/// The interface over the small flow, as an engine that started with this flow runs beside the page, the files beside
/// the flows being those of the repository on the disk.
fn beside_an_engine_that_runs(installed: Option<flow::Compiled>) -> axum::Router {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
    web::router(Flows(vec![Offered {
        name: SHOWN.to_string(),
        shown: Shared::new(Ok(tiny())).read(),
        has: Box::new(has),
        alike: Alike {
            root: Some(root),
            flow: None,
            project: None,
        },
        installed: installed.map(std::sync::Arc::new),
    }]))
}

// With an engine beside the page, what an agent is sent is said from the files the engine started with, whatever the
// disk says now: the words of the version it runs. Where no engine runs, the disk is read. Fails where the panel reads
// the directory with an engine beside it, in the parts of the message (the heading of a return sent back) and in what an
// act writes.
#[tokio::test]
async fn the_page_says_what_the_engine_runs_and_not_what_the_disk_says_now() {
    let installed = tiny_with_the_files_beside_the_flows(|held| {
        let sent_back = held.get_mut("agents/return/sent_back.toml").expect("the file");
        *sent_back = sent_back.replace("## What you returned was sent back", "## Sent back once");
        let merge = held.get_mut("agents/acts/merge.toml").expect("the file");
        *merge = merge.replace("The branch {branch} is merged", "Branch {branch} merged");
    });
    let said = get_json(
        &beside_an_engine_that_runs(Some(installed)),
        "/api/v1/flows/shown/given",
    )
    .await;
    assert_eq!(said["state"], json!("compiled"), "{said}");
    let said = said.to_string();
    assert!(
        said.contains("## Sent back once"),
        "the held words are not said: {said}"
    );
    assert!(
        said.contains(r#""text":"Branch ""#) && !said.contains(r#""text":"The branch ""#),
        "the held words of the act are not said (its places are pieces of their own): {said}"
    );
    assert!(
        !said.contains("## What you returned was sent back"),
        "the disk's words are said: {said}"
    );

    let on_disk = get_json(&beside_an_engine_that_runs(None), "/api/v1/flows/shown/given")
        .await
        .to_string();
    assert!(on_disk.contains("## What you returned was sent back"), "{on_disk}");
    assert!(!on_disk.contains("## Sent back once"), "{on_disk}");
}
