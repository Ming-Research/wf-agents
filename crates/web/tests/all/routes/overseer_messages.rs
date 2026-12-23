//! The messages between the overseer and a project's architect, through the routes that read and say them and the
//! engine's `wait`: a request the architect made stands in `wait` until the overseer's words say they read it; the
//! words reach the architect as an entry of what it is told, and are kept among the messages with their number; what
//! cannot be told is refused with why.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::http::StatusCode;
use decide::{BlockId, HaltId, RunId};
use serde_json::{Value, json};
use service::Scripted;
use store::{Storage, Store, WorkNumber};

use crate::routes::{
    START, get_json, levels, pass, post, post_as, post_text, projects, refused, running_compiled, trial_script,
};

/// The flow of a project's architect, as far as these tests need it: the flow of a deliverable item as the repository
/// defines it (`flow/deliver`), named `keeper`, whose items stand at a root and whose work keeps what its architect is
/// told, as the repository's file beside the flows defines it, shown on its card.
fn keeper_flow() -> flow::Compiled {
    let mut source = flow::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/deliver"))
        .expect("the deliver flow is read");
    source.flow = (source.flow)
        .replacen("name = \"deliver\"", "name = \"keeper\"\nroot = true", 1)
        .replacen(
            "data = [\"background\", \"dependencies\", \"running\"]",
            "data = [\"background\", \"dependencies\", \"running\", \"architects\"]",
            1,
        );
    let architects = include_str!("../../../../../flow/data/architects.toml");
    source.files.insert(
        "../data/architects.toml".to_string(),
        format!("shown = true\n{architects}"),
    );
    let has = flow::Has {
        sources: [driver::DEPENDENCIES, driver::RUNNING, driver::entries::ARCHITECTS]
            .map(str::to_string)
            .into(),
        texts: driver::texts(),
        acts: ["deliver".to_string()].into(),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the keeper's flow compiles")
}

/// The engine on the keeper's flow, with the tool `act` as the repository's file says it, which bounds what one `tell`
/// says; the store's file; and the loop's handle.
fn keeping() -> (crate::routes::Running, PathBuf, service::Handle) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("store.sqlite");
    let store = Store::open(&file).unwrap();
    let mut carriers = Scripted::new(trial_script()).carriers(&projects());
    let tool = include_str!("../../../../../flow/agents/tools/act.toml");
    carriers.acting = Some(Arc::new(service::Acting {
        tool: toml::from_str(tool).expect("the file of act reads"),
        levels: levels(),
    }));
    let bound = web::items_cache::BOUND_MS;
    let (running, _, handle) = running_compiled(Box::new(store), dir, carriers, keeper_flow(), levels(), bound);
    (running, file, handle)
}

/// The architect of the project `trial`, the root on the keeper's flow, added: its work's number.
async fn architect(router: &axum::Router) -> u64 {
    let root = json!({
        "title": "Keep trial",
        "dependsOn": [],
        "project": "trial",
        "flow": "keeper",
        "writes": [],
        "root": true,
    });
    let (status, answer) = post(router, "/api/v1/items", &root).await;
    assert_eq!(status, StatusCode::OK, "the architect is added: {answer}");
    answer["work"].as_u64().expect("the architect has a work")
}

/// A request the architect of `trial`, the work of this number, makes of the overseer, kept as a batch keeps it.
fn asks(file: &Path, work: u64, text: &str) {
    let mut store = Store::open(file).expect("the store opens beside the engine");
    let by = work::Actor::Architect {
        project: "trial".to_string(),
        work,
        run: RunId(1),
        call: HaltId(1),
    };
    (store.keep_overseer_request(&by, text, work::Time(START))).expect("the request is kept");
}

/// The overseer's words to the project's architect, as having read its messages up to `after`: the answer.
async fn tells(router: &axum::Router, project: &str, after: u64, text: &str) -> (StatusCode, Value) {
    let body = json!({ "after": after, "text": text });
    let path = format!("/api/v1/projects/{project}/overseer-messages");
    post_as(router, &path, &body, Some("session:overseer")).await
}

/// The lines of an answer of `wait` that are about requests of the overseer.
fn request_lines(answer: &Value) -> Vec<Value> {
    (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["kind"] == json!("requests"))
        .cloned()
        .collect()
}

// A request the architect made stands in `wait` as a line of requests of its project, and the page of the project's
// messages gives it not answered; the overseer's words, said as having read it, take the next number, answer it, and
// reach the architect as an entry of what it is told; then `wait` gives no line of it. Fails where the request is not
// given, the words take another number, the entry is missing, or the line stands once the request is answered.
#[tokio::test(start_paused = true)]
async fn a_request_stands_in_wait_until_the_overseers_words_that_read_it_reach_the_architect() {
    let (running, file, handle) = keeping();
    let router = &running.router;
    let work = architect(router).await;
    pass(1000).await;
    asks(&file, work, "Install the linker on the CI machine.");
    let lines = request_lines(&get_json(router, "/api/v1/attention").await);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(
        (&lines[0]["project"], &lines[0]["requests"], &lines[0]["of"]["work"]),
        (&json!("trial"), &json!(1), &json!(work))
    );
    let page = get_json(router, "/api/v1/projects/trial/overseer-messages").await;
    assert_eq!((&page["latest"], &page["read"]), (&json!(1), &json!(0)), "{page}");
    assert_eq!(
        (&page["messages"][0]["side"], &page["messages"][0]["answered"]),
        (&json!("architect"), &json!(false))
    );
    assert_eq!(
        tells(router, "trial", 1, "Installed.").await,
        (StatusCode::OK, json!({ "n": 2, "unread": 0 }))
    );
    pass(1000).await;
    assert_eq!(
        request_lines(&get_json(router, "/api/v1/attention").await),
        Vec::<Value>::new()
    );
    let page = get_json(router, "/api/v1/projects/trial/overseer-messages?count=1").await;
    assert_eq!((&page["latest"], &page["read"]), (&json!(2), &json!(1)), "{page}");
    assert_eq!(
        page["messages"].as_array().map(Vec::len),
        Some(1),
        "a page of one holds one"
    );
    assert_eq!(
        (&page["messages"][0]["side"], &page["messages"][0]["after"]),
        (&json!("overseer"), &json!(1))
    );
    let told = handle.read(move |driver| {
        let kept = driver.work(WorkNumber(work)).expect("the architect's work");
        let block = BlockId::from("architects");
        let versions = decide::versions(&kept.work.records);
        (versions.get(&block).into_iter().flatten())
            .filter_map(|v| {
                kept.work
                    .contents
                    .get(&(block.clone(), v.at))
                    .map(|c| c.read().expect("the text is held").to_string())
            })
            .collect::<Vec<String>>()
    });
    assert_eq!(told.await.expect("the driver reads"), ["The overseer:\n\nInstalled."]);
}

// What cannot be told or read is refused with why: a project the installation does not name, a page larger than one
// holds, words that cannot be read or say nothing, words longer than one `tell` takes, words that say they read past
// the latest message, and words to a project with no architect. Fails where any of them is taken, or refused with
// another status or with no reason.
#[tokio::test(start_paused = true)]
async fn what_cannot_be_told_or_read_is_refused_with_why() {
    let (running, _file, _handle) = keeping();
    let router = &running.router;
    architect(router).await;
    pass(1000).await;
    let path = "/api/v1/projects/trial/overseer-messages";
    assert_eq!(
        refused(router, "/api/v1/projects/nowhere/overseer-messages").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        refused(router, &format!("{path}?count=101")).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(tells(router, "nowhere", 0, "Hello.").await.0, StatusCode::NOT_FOUND);
    assert_eq!(post_text(router, path, "not words").await.0, StatusCode::BAD_REQUEST);
    let refusal = |status: StatusCode, words: &str| (status, words.to_string());
    let why = |answer: (StatusCode, Value)| (answer.0, answer.1["error"].as_str().unwrap_or_default().to_string());
    let nothing = why(tells(router, "trial", 0, "  ").await);
    assert_eq!(
        nothing,
        refusal(
            StatusCode::UNPROCESSABLE_ENTITY,
            "The words say nothing: nothing was told."
        )
    );
    let long = why(tells(router, "trial", 0, &"a".repeat(4097)).await);
    assert_eq!(long.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(long.1.contains("4097 bytes, more than the 4096"), "{long:?}");
    let past = why(tells(router, "trial", 5, "Done.").await);
    assert_eq!(past.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(past.1.contains("up to message 5, but the latest is 0"), "{past:?}");
    let none = why(tells(router, "other", 0, "Hello.").await);
    assert_eq!(none.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(none.1.contains("project other has no architect to tell"), "{none:?}");
    let page = get_json(router, path).await;
    assert_eq!(page["latest"], json!(0), "something refused was kept: {page}");
}

// Words said as having read less than the architect asked are kept, and answered with how many of its requests stand
// unread. Fails where the count is left out.
#[tokio::test(start_paused = true)]
async fn words_said_with_a_request_unread_are_answered_with_how_many_stand_unread() {
    let (running, file, _handle) = keeping();
    let router = &running.router;
    let work = architect(router).await;
    pass(1000).await;
    asks(&file, work, "Install the linker on the CI machine.");
    assert_eq!(
        tells(router, "trial", 0, "Still looking.").await,
        (StatusCode::OK, json!({ "n": 2, "unread": 1 }))
    );
}
