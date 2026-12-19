//! `POST /api/v1/items/changes`, where a change ends an item as merged outside the engine: the host of the item's project
//! is asked whether the pull request named is merged into the project's main, and the item is ended only if it says so.
//! A pull request it says is not merged, a host that could not answer for now and an item with no project refuse the
//! change, in words, with nothing of it made; a change that needs no answer of the host asks none.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::http::StatusCode;
use decide::{Hindrance, Obstacle, Retry};
use serde_json::{Value, json};
use service::script::MergedPullScript;
use service::{PullMergedSaid, PullUnasked, Round, RoundReply, Rounds, Scripted};
use store::Store;

use crate::routes::{Running, add_item, get_json, greeted, post, running_carried, trial_script};

const CHANGES: &str = "/api/v1/items/changes";

/// What the host of the project says when it is asked whether a pull request is merged, besides the script's: asked
/// for every pull request, it could not answer for now, in so many seconds to ask again, where `hindered` says so.
/// Every question is counted.
struct Asking {
    acts: Arc<dyn Rounds>,
    hindered: Option<u64>,
    asked: Arc<AtomicUsize>,
}

impl Rounds for Asking {
    fn give(&self, round: Round, reply: RoundReply) {
        self.acts.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.acts.stop(round, reply);
    }

    fn pull_merged(&self, project: &str, number: u64) -> Pin<Box<dyn Future<Output = PullMergedSaid> + Send + '_>> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        match self.hindered {
            Some(seconds) => Box::pin(async move {
                Err(PullUnasked {
                    why: "HTTP 503: Service Unavailable".to_string(),
                    hindrance: Some(Hindrance {
                        obstacle: Obstacle::Fault,
                        retry: Some(Retry::In(seconds)),
                    }),
                })
            }),
            None => self.acts.pull_merged(project, number),
        }
    }
}

/// The trial flow run with its script, whose host says the pull request numbered 9 of the project `trial` is merged, and
/// the number of questions asked of it.
pub(super) fn running_asking(hindered: Option<u64>) -> (Running, Arc<AtomicUsize>) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    script.merged.push(MergedPullScript {
        project: "trial".to_string(),
        number: 9,
        into: None,
    });
    let mut carriers = Scripted::new(script).carriers(&crate::routes::projects());
    let asked = Arc::new(AtomicUsize::new(0));
    carriers.acts = Arc::new(Asking {
        acts: carriers.acts.clone(),
        hindered,
        asked: asked.clone(),
    });
    (running_carried(Box::new(store), dir, carriers), asked)
}

pub(super) fn ended_as_merged(pull: u64, item: u64) -> Value {
    json!({ "why": "Done in a session.", "changes": [{ "kind": "mergedOutside", "item": item, "pull": pull }] })
}

/// What the work of the item (#2, the trial item) is doing now, by its kind.
async fn now(router: &axum::Router) -> Value {
    get_json(router, "/api/v1/works/2").await["summary"]["now"]["kind"].clone()
}

fn refused(status: StatusCode, words: &(StatusCode, Value)) -> &str {
    assert_eq!(words.0, status, "{words:?}");
    words.1["error"].as_str().expect("the refusal says why")
}

// A pull request the host says is merged into main ends the item as merged outside the engine, and one it has none of,
// or says is open, is refused in words with the item left as it was. Fails where the number is taken as it is given.
#[tokio::test(start_paused = true)]
async fn an_item_is_ended_as_merged_outside_only_by_a_pull_request_the_host_says_is_merged() {
    let (running, asked) = running_asking(None);
    let router = &running.router;
    greeted(router).await;
    let before = now(router).await;
    assert_ne!(before, "merged");
    let said = post(router, CHANGES, &ended_as_merged(8, 2)).await;
    let words = refused(StatusCode::UNPROCESSABLE_ENTITY, &said);
    assert!(
        words.contains("Pull request 8 is not merged into the main of the project of #2")
            && words.contains("the host has no pull request 8")
            && words.contains("not ended as merged outside the engine"),
        "{words}"
    );
    assert_eq!(now(router).await, before, "the item was not ended");
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    assert_eq!(
        post(router, CHANGES, &ended_as_merged(9, 2)).await,
        (StatusCode::OK, json!({ "changed": [true] }))
    );
    assert_eq!(asked.load(Ordering::SeqCst), 2);
}

// Changes asked together are made all or none: one that names a pull request the host does not say is merged makes none
// of them, and is named by its place among them. Fails where the others are made.
#[tokio::test(start_paused = true)]
async fn one_pull_request_not_merged_makes_none_of_the_changes_asked_with_it() {
    let (running, _) = running_asking(None);
    let router = &running.router;
    add_item(
        router,
        &json!({
            "title": "First",
            "dependsOn": [],
            "project": "trial",
            "flow": "trial",
            "writes": [{ "block": "request", "content": "Please.", "value": null }],
        }),
    )
    .await;
    let asked = json!({ "why": "Both.", "changes": [
        { "kind": "title", "item": 2, "title": "First, narrowed" },
        { "kind": "mergedOutside", "item": 2, "pull": 8 },
    ]});
    let said = post(router, CHANGES, &asked).await;
    let words = refused(StatusCode::UNPROCESSABLE_ENTITY, &said);
    assert!(
        words.contains("Change 2: pull request 8 is not merged") && words.contains("so none of the changes was made"),
        "{words}"
    );
    let items = get_json(router, "/api/v1/items").await;
    assert_eq!(items["items"][1]["title"], "First", "the title was not changed");
}

// A host that could not answer for now says nothing of the pull request: the change is refused at once, the answer says
// the pull request was not checked and in how many seconds to ask again, and its status tells the caller to ask again
// (503) where a refusal is 422. Fails where the pull request is taken as checked or the wait is not said.
#[tokio::test(start_paused = true)]
async fn a_host_that_cannot_answer_for_now_refuses_at_once_and_says_when_to_ask_again() {
    let (running, asked) = running_asking(Some(30));
    let router = &running.router;
    greeted(router).await;
    let before = now(router).await;
    let said = post(router, CHANGES, &ended_as_merged(9, 2)).await;
    let words = refused(StatusCode::SERVICE_UNAVAILABLE, &said);
    assert!(
        words.contains("Pull request 9 was not checked")
            && words.contains("HTTP 503")
            && words.contains("ask again in 30 seconds"),
        "{words}"
    );
    assert_eq!(now(router).await, before, "the item was not ended");
    assert_eq!(asked.load(Ordering::SeqCst), 1, "no second try is made out of sight");
}

// What the engine refuses for itself it refuses in its own words, and asks the host nothing for: an item that is not
// there, a pull request numbered 0 and a change that ends no item. Fails where the host is asked, or where the words are
// those of the host's answer.
#[tokio::test(start_paused = true)]
async fn a_change_the_engine_refuses_anyway_and_one_that_ends_no_item_ask_the_host_nothing() {
    let (running, asked) = running_asking(None);
    let router = &running.router;
    greeted(router).await;
    let said = post(router, CHANGES, &ended_as_merged(9, 99)).await;
    assert_eq!(
        refused(StatusCode::UNPROCESSABLE_ENTITY, &said),
        "There is no item #99."
    );
    let said = post(router, CHANGES, &ended_as_merged(0, 2)).await;
    assert_eq!(
        refused(StatusCode::UNPROCESSABLE_ENTITY, &said),
        "A pull request that ended an item has a number above 0."
    );
    let titled = json!({ "why": "Retitled.", "changes": [{ "kind": "title", "item": 2, "title": "Greet them" }] });
    assert_eq!(
        post(router, CHANGES, &titled).await,
        (StatusCode::OK, json!({ "changed": [true] }))
    );
    assert_eq!(asked.load(Ordering::SeqCst), 0, "the host was asked nothing");
}
