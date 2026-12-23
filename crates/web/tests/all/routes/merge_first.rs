//! A work that merges first, as `wait` and the list of items give it.

use std::sync::Arc;

use axum::http::StatusCode;
use engine::{Came, Spent};
use serde_json::{Value, json};
use service::{Round, RoundReply, Rounds, Scripted};
use store::Store;

use crate::routes::{
    add_item, get_json, levels, pass, post, projects, running_compiled, set, trial_flow, trial_has, trial_script,
};

/// The plan's round finds main in conflict and stays under way, as does a round of any other cell.
struct Conflicted;

impl Rounds for Conflicted {
    fn give(&self, round: Round, reply: RoundReply) {
        if round.cell.id.as_str() == "plan" {
            (reply.teller()).main_conflicted("c0ffee".to_string(), vec!["src/lib.rs".to_string()]);
        }
    }

    fn stop(&self, _: Round, reply: RoundReply) {
        reply.ended(Came::default(), Spent::NOTHING);
    }
}

/// The lines of an answer of `wait` that say a work merges first or stopped.
fn merging(answer: &Value) -> Vec<Value> {
    (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["kind"] == "mergesFirst")
        .cloned()
        .collect()
}

// `wait` gives a work's beginning to merge first once, with the latest time it lasts to, and the list of items gives
// that time with the work. Fails where the line or the time is left out, or the line is given again.
#[tokio::test(start_paused = true)]
async fn wait_gives_a_beginning_of_merging_first_once_and_the_list_the_latest_it_lasts() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(trial_script()).carriers(&projects());
    carriers.agents = Arc::new(Conflicted);
    let mut source = trial_flow();
    (source.flow)
        .push_str("\n[merge_first]\nconflicts = 1\nminutes = 60\ndone = { block = \"ready\", value = \"yes\" }\n");
    let source = set(
        source,
        "blocks/ready.toml",
        "from = \"owner\"\nshown = true\nvalues = [\"yes\", \"no\"]\n",
    );
    let source = set(
        source,
        "blocks/merge_first.toml",
        include_str!("../../../../../flow/data/merge_first.toml"),
    );
    let mut has = trial_has(&source);
    has.sources.insert(flow::MERGE_FIRST.to_string());
    let compiled = flow::compile(&source, &has).unwrap();
    let (running, _, _) = running_compiled(
        Box::new(store),
        dir,
        carriers,
        compiled,
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let item = json!({
        "title": "Greet the user",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [
            { "block": "request", "content": "Greet the user, please.", "value": null },
            { "block": "ready", "content": "The review passed.", "value": "yes" },
        ],
        "follow": true,
    });
    assert_eq!(add_item(router, &item).await.0, StatusCode::OK);
    pass(1000).await;
    let mark = get_json(router, "/api/v1/attention").await["mark"].clone();
    let open = json!({ "kind": "open", "item": 2 });
    let (status, body) = post(router, "/api/v1/engine/acts", &open).await;
    assert!(status.is_success(), "{body}");
    pass(1000).await;
    let path = format!("/api/v1/attention?since={}", mark.as_str().unwrap());
    let told = get_json(router, &path).await;
    let [line] = &merging(&told)[..] else {
        panic!("one line of merging first: {told}");
    };
    assert_eq!(line["of"]["work"], json!(2), "{line}");
    let until = line["since"].as_u64().unwrap() + 60 * 60 * 1000;
    assert_eq!(line["until"], json!(until), "{line}");
    let path = format!("/api/v1/attention?since={}", told["mark"].as_str().unwrap());
    let again = get_json(router, &path).await;
    assert_eq!(merging(&again), Vec::<Value>::new(), "{again}");
    let listed = get_json(router, "/api/v1/items").await;
    let item = (listed["items"].as_array().unwrap().iter())
        .find(|item| item["number"] == 2)
        .unwrap_or_else(|| panic!("no item: {listed}"));
    assert_eq!(item["work"]["mergesFirstUntil"], json!(until), "{item}");
}
