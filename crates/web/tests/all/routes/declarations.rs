//! `GET /api/v1/settings` for the projects: each project's tables of the installation's file are shown with the project,
//! not among the installation's, with whether its checkout is a git checkout that has its main branch, and, where the
//! engine holds the project because its declaration cannot be used, why, in the engine's words. A project the engine
//! holds and the file leaves out is shown too, as any table the file leaves out is.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};
use service::{Scripted, Service, TokioClock};
use store::Store;
use web::settings::Install;

use crate::routes::{START, get_json, post, trial_flow, trial_has, trial_script};

/// The route of the settings.
const PATH: &str = "/api/v1/settings";

/// The installation's file as it is now: the agents, and three projects, the first hosted on GitHub, the last added
/// after the engine started.
const FILE: &str = r#"[agents]
command = "claude"

[projects.wf-agents]
repo = "/repos/wf-agents"
main = "main"

[projects.wf-agents.github]
repository = "owner/wf-agents"

[projects.notes]
repo = "/repos/notes"
main = "main"

[projects.drafts]
repo = "/repos/drafts"
main = "main"
"#;

/// Why the engine holds `notes`, in its words.
const HELD: &str = "refs/heads/main:wf-agents.toml, the project's declaration on main where works branch from, cannot \
                    be read: fatal: path 'wf-agents.toml' does not exist in 'refs/heads/main'";

/// The stand-in for the engine's reading of the settings: the file's tables as they are.
fn read(text: &str) -> Result<Value, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    serde_json::to_value(&table).map_err(|e| e.to_string())
}

/// Why the engine holds a project as the page of [`serving`] first finds it: `notes` is held.
fn held_as_started() -> BTreeMap<String, String> {
    BTreeMap::from([("notes".to_string(), HELD.to_string())])
}

/// The settings' routes over [`FILE`], the engine having started on another file: one without `drafts`, and with
/// `old`, which the file has since lost; it holds `notes`.
fn serving() -> (Router, tempfile::TempDir) {
    let declarations = held_as_started();
    serving_with(Box::new(move || declarations.clone()))
}

/// [`serving`], the page asking the engine which projects it holds by this.
fn serving_with(shown: web::settings::ShownDeclarations) -> (Router, tempfile::TempDir) {
    serving_asking(
        shown,
        Vec::new(),
        Box::new(|_, _| Box::pin(async { Err("no program is asked here".to_string()) })),
    )
}

/// [`serving_with`], the engine knowing these agents' programs and asking them their models by this.
fn serving_asking(
    shown: web::settings::ShownDeclarations,
    programs: Vec<web::settings::Registered>,
    ask_models: web::settings::AskModels,
) -> (Router, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(&trial_flow(), &trial_has(&flow::Source::default())).unwrap();
    let clock = Arc::new(TokioClock::new(work::Time(START)));
    // The engine holds the slots of no project here, so that each project's tables are shown as the file and the
    // engine's reading of it give them, with no slots beside them.
    let mut carriers = Scripted::new(trial_script()).carriers(&crate::routes::projects());
    carriers.slots = BTreeMap::new();
    let (service, inbox) = Service::open(
        Box::new(store),
        vec![flow],
        carriers,
        clock,
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let handle = service.handle();
    tokio::spawn(service.run(inbox));
    let file = dir.path().join("install.toml");
    std::fs::write(&file, FILE).unwrap();
    let mut running = read(FILE).unwrap();
    let projects = running["projects"].as_object_mut().unwrap();
    projects.remove("drafts");
    projects.insert("old".to_string(), json!({ "repo": "/repos/old", "main": "main" }));
    let install = Install {
        file,
        read: Box::new(read),
        running: service::Swap::new(running),
        declarations: shown,
        // Every checkout the file gives is the root of a work tree and has its main branch, but where the directory is
        // `/repos/drafts`: git's words are those of `rev-parse --is-inside-work-tree --show-prefix --verify`.
        git: Box::new(|dir, _| {
            use std::os::unix::process::ExitStatusExt;
            let (code, stdout, stderr) = if dir.ends_with("drafts") {
                (128, "", "fatal: not a git repository\n")
            } else {
                (0, "true\n\n0123456789abcdef0123456789abcdef01234567\n", "")
            };
            Ok(std::process::Output {
                status: std::process::ExitStatus::from_raw(code << 8),
                stdout: stdout.as_bytes().to_vec(),
                stderr: stderr.as_bytes().to_vec(),
            })
        }),
        programs,
        raised: Vec::new(),
        keys: Vec::new(),
        start: Box::new(|_, _| web::settings::StartReading::default()),
        apply: Box::new(|_| Box::pin(async { Ok(()) })),
        ask_models,
    };
    (web::settings::router(install, handle), dir)
}

/// A key of a table as the page is given it.
fn key(key: &str, written: Option<&str>, running: Option<&str>) -> Value {
    json!({ "key": key, "written": written, "running": running, "change": null })
}

/// A table as the page is given it.
fn table(name: &str, left_out: bool, keys: Vec<Value>) -> Value {
    json!({ "name": name, "leftOut": left_out, "keys": keys })
}

// The installation's own tables hold no project's; each project, in the order of its first table, then the one the
// engine runs that the file leaves out, has its tables, each key beside what the engine runs with where that differs;
// whether its checkout has its main branch, with git's words where it does not; and why the engine holds it, where it
// does. Fails where a project's tables are among the installation's, the checkout of a project the file gives none of is
// asked, or the reason a project is held is not the engine's.
#[tokio::test(start_paused = true)]
async fn each_project_is_shown_with_its_tables_of_the_file_its_checkout_and_why_the_engine_holds_it() {
    let (router, _dir) = serving();
    let page = get_json(&router, PATH).await;
    let installation: Vec<&str> = (page["tables"].as_array().expect("the tables").iter())
        .map(|table| table["name"].as_str().expect("a name"))
        .collect();
    assert_eq!(installation, ["agents"]);
    assert_eq!(
        page.get("declarationFile"),
        None,
        "nothing of the page reads the declaration's file"
    );
    let repo = |name: &str| format!("\"/repos/{name}\"");
    assert_eq!(
        page["projects"],
        json!([
            {
                "name": "wf-agents",
                "tables": [
                    table("projects.wf-agents", false, vec![
                        key("repo", Some(repo("wf-agents").as_str()), None),
                        key("main", Some("\"main\""), None),
                    ]),
                    table("projects.wf-agents.github", false, vec![
                        key("repository", Some("\"owner/wf-agents\""), None),
                    ]),
                ],
                "checkout": { "found": true },
            },
            {
                "name": "notes",
                "tables": [table("projects.notes", false, vec![
                    key("repo", Some(repo("notes").as_str()), None),
                    key("main", Some("\"main\""), None),
                ])],
                "checkout": { "found": true },
                "held": HELD,
            },
            {
                "name": "drafts",
                "tables": [table("projects.drafts", false, vec![
                    key("repo", Some(repo("drafts").as_str()), Some("none")),
                    key("main", Some("\"main\""), Some("none")),
                ])],
                "checkout": { "found": false, "why": "git rev-parse --is-inside-work-tree --show-prefix --verify --quiet refs/heads/main^{commit}: fatal: not a git repository" },
            },
            {
                "name": "old",
                "tables": [table("projects.old", true, vec![
                    key("main", None, Some("\"main\"")),
                    key("repo", None, Some(repo("old").as_str())),
                ])],
            },
        ])
    );
}

// Why the engine holds a project is what it has when the page asks, not what it was when the page was made: a project
// the engine comes to hold shows why, and one it lets go no more. Fails where the page keeps what it was given once.
#[tokio::test(start_paused = true)]
async fn a_project_the_engine_holds_later_is_shown_held_with_its_reason_as_the_engine_has_it_then() {
    let now = Arc::new(std::sync::Mutex::new(held_as_started()));
    let shown = now.clone();
    let (router, _dir) = serving_with(Box::new(move || shown.lock().unwrap().clone()));
    let held_of = |page: &Value, name: &str| {
        (page["projects"].as_array().expect("projects").iter())
            .find(|project| project["name"] == name)
            .unwrap_or_else(|| panic!("no project {name}"))
            .get("held")
            .cloned()
    };
    let before = get_json(&router, PATH).await;
    assert_eq!(held_of(&before, "wf-agents"), None);
    assert_eq!(held_of(&before, "notes"), Some(json!(HELD)));
    {
        let mut held = now.lock().unwrap();
        held.remove("notes");
        held.insert("wf-agents".to_string(), "its declaration cannot be read".to_string());
    }
    let after = get_json(&router, PATH).await;
    assert_eq!(
        held_of(&after, "wf-agents"),
        Some(json!("its declaration cannot be read"))
    );
    assert_eq!(held_of(&after, "notes"), None);
}

// The owner has a program asked its models: the answer is what it said, the page is given it from then on, and an asking
// that fails leaves the list before it, with why. A program the engine does not know is refused, and is started by nothing.
#[tokio::test(start_paused = true)]
async fn the_models_a_program_says_are_kept_for_the_page_and_stay_where_it_later_says_none() {
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let record = asked.clone();
    let ask: web::settings::AskModels = Box::new(move |program, command| {
        let mut asked = record.lock().unwrap();
        asked.push((program, command));
        let first = asked.len() == 1;
        Box::pin(async move {
            match first {
                true => Ok((7, vec![program::Model::at("claude-opus-5-6", ["high"].into_iter())])),
                false => Err("claude cannot be run".to_string()),
            }
        })
    });
    let claude = web::settings::Registered {
        name: "claude".to_string(),
        priced: false,
        compact_range: (100_000, 1_000_000),
        logins: false,
        cache_minutes: None,
    };
    let (router, _dir) = serving_asking(Box::new(BTreeMap::new), vec![claude], ask);
    let path = "/api/v1/settings/models";
    assert_eq!(get_json(&router, PATH).await["models"], json!([]));
    let models = json!([{ "name": "claude-opus-5-6", "efforts": ["high"] }]);
    let said = json!({ "program": "claude", "models": models, "saidAt": 7, "failed": null });
    let (status, answer) = post(&router, path, &json!({ "program": "claude" })).await;
    assert_eq!((status, answer), (StatusCode::OK, said.clone()));
    assert_eq!(get_json(&router, PATH).await["models"], json!([said]));
    let failed = json!({ "program": "claude", "models": models, "saidAt": 7, "failed": "claude cannot be run" });
    let (_, answer) = post(&router, path, &json!({ "program": "claude" })).await;
    assert_eq!(answer, failed);
    assert_eq!(get_json(&router, PATH).await["models"], json!([failed]));
    let (status, _) = post(&router, path, &json!({ "program": "rm" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let claude = ("claude".to_string(), "claude".to_string());
    assert_eq!(*asked.lock().unwrap(), [claude.clone(), claude]);
}
