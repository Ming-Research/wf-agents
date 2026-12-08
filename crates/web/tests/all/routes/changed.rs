//! What a work changed and the pull request it is checked through: its summary's `changed` and `pull`, and
//! `GET /api/v1/works/{work}/changes` and `.../changes/diff`, as the carrier of its project's repository says them off
//! the loop.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use axum::http::StatusCode;
use serde_json::{Value, json};
use service::script::MergedPullScript;
use service::{
    Changes, Diff, Diffstat, FileChanged, OfWork, Pull, PullMergedSaid, Round, RoundReply, Rounds, Scripted, Seen,
};
use store::Store;

use crate::routes::{Running, get_json, greeted, pass, post, refused, running, running_carried, trial_script};

/// The trial's acts, whose repository says each work changed two files, ten lines added and three removed, gives the
/// changes of work 2 and the diff of its `src/a.rs`, and names the pull request numbered 5 for each work it is told
/// merged.
struct Repository {
    acts: Arc<dyn Rounds>,
}

impl Rounds for Repository {
    fn give(&self, round: Round, reply: RoundReply) {
        self.acts.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.acts.stop(round, reply);
    }

    fn pull_merged(&self, project: &str, number: u64) -> Pin<Box<dyn Future<Output = PullMergedSaid> + Send + '_>> {
        self.acts.pull_merged(project, number)
    }

    fn seen(&self, of: OfWork) -> Pin<Box<dyn Future<Output = Result<Seen, String>> + Send + '_>> {
        Box::pin(async move {
            let changed = Diffstat {
                files: 2,
                added: 10,
                removed: 3,
            };
            // The pull request an item was ended by outside the engine is the one the host gives; one that merged is
            // named by what its merge wrote.
            let pull = (of.outside.or(of.merged.map(|_| 5))).map(|number| Pull {
                number,
                url: format!("https://github.com/o/r/pull/{number}"),
            });
            Ok(Seen {
                changed: Some(changed),
                pull,
            })
        })
    }

    fn changes(&self, of: OfWork) -> Pin<Box<dyn Future<Output = Result<Option<Changes>, String>> + Send + '_>> {
        Box::pin(async move {
            let file = |path: &str, added, removed, binary| FileChanged {
                path: path.to_string(),
                added,
                removed,
                binary,
            };
            Ok((of.work.0 == 2).then(|| Changes {
                base: "b0".to_string(),
                head: "h1".to_string(),
                files: vec![file("logo.png", 0, 0, true), file("src/a.rs", 10, 3, false)],
            }))
        })
    }

    fn diff(
        &self,
        of: OfWork,
        path: String,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Diff>, String>> + Send + '_>> {
        Box::pin(async move {
            Ok((of.work.0 == 2 && path == "src/a.rs").then(|| Diff {
                path,
                text: "--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1 @@\n-old\n+new".to_string(),
                cut: None,
            }))
        })
    }
}

/// The trial's acts, whose repository cannot say what git said of any work.
struct NoGit {
    acts: Arc<dyn Rounds>,
}

impl Rounds for NoGit {
    fn give(&self, round: Round, reply: RoundReply) {
        self.acts.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.acts.stop(round, reply);
    }

    fn seen(&self, _: OfWork) -> Pin<Box<dyn Future<Output = Result<Seen, String>> + Send + '_>> {
        Box::pin(async { Err("git is not there".to_string()) })
    }

    fn changes(&self, _: OfWork) -> Pin<Box<dyn Future<Output = Result<Option<Changes>, String>> + Send + '_>> {
        Box::pin(async { Err("git is not there".to_string()) })
    }

    fn diff(&self, _: OfWork, _: String) -> Pin<Box<dyn Future<Output = Result<Option<Diff>, String>> + Send + '_>> {
        Box::pin(async { Err("git is not there".to_string()) })
    }
}

/// The script's agents, whose first round says, as the host would as it checks the work, the pull request it is
/// checked through.
struct Pulling {
    agents: Arc<dyn Rounds>,
}

impl Rounds for Pulling {
    fn give(&self, round: Round, reply: RoundReply) {
        if (round.work.0, round.run.0, round.number) == (2, 1, 1) {
            reply.hosting().pulled(7, "https://github.com/o/r/pull/7".to_string());
        }
        self.agents.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.agents.stop(round, reply);
    }
}

/// The trial flow run with its script, its acts' repository as [`Repository`] says it, and its agents' first round
/// saying its pull request where `pulling`.
fn with_repository(pulling: bool) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    // The trial's host says the pull request numbered 9 is merged, which the item of a work ended as merged outside the
    // engine names.
    let mut script = trial_script();
    script.merged.push(MergedPullScript {
        project: "trial".to_string(),
        number: 9,
        into: None,
    });
    let mut carriers = Scripted::new(script).carriers(&crate::routes::projects());
    carriers.acts = Arc::new(Repository {
        acts: carriers.acts.clone(),
    });
    if pulling {
        carriers.agents = Arc::new(Pulling {
            agents: carriers.agents.clone(),
        });
    }
    running_carried(Box::new(store), dir, carriers)
}

#[tokio::test(start_paused = true)]
async fn a_works_summary_says_what_it_changed_and_the_pull_request_it_keeps() {
    let running = with_repository(true);
    let router = &running.router;
    greeted(router).await;
    let summary = get_json(router, "/api/v1/works/2").await["summary"].clone();
    let changed = json!({ "files": 2, "added": 10, "removed": 3 });
    let pull = json!({ "number": 7, "url": "https://github.com/o/r/pull/7" });
    assert_eq!((&summary["changed"], &summary["pull"]), (&changed, &pull));
    assert_eq!(
        summary["lookFailed"],
        Value::Null,
        "a look that ended well says nothing: {summary}"
    );
    let listed = get_json(router, "/api/v1/items").await["items"][1]["work"].clone();
    assert_eq!(listed, summary, "the list gives the same summary");
}

// A work that merged before works kept their pull requests is given the one the commit its merge made names, which the
// repository's carrier reads from what the merge wrote; a work that has not merged is asked for none.
#[tokio::test(start_paused = true)]
async fn a_work_that_merged_keeping_no_pull_request_is_given_the_one_its_merge_names() {
    let running = with_repository(false);
    let router = &running.router;
    greeted(router).await;
    assert_eq!(
        get_json(router, "/api/v1/works/2").await["summary"]["pull"],
        Value::Null
    );
    let answer = json!({ "kind": "goOn", "halt": 2 });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &answer).await.0,
        StatusCode::NO_CONTENT
    );
    // The read that finds the work merged does not wait for the look at its repository, which names the pull request:
    // the next read gives it.
    let pull = json!({ "number": 5, "url": "https://github.com/o/r/pull/5" });
    let mut summary = Value::Null;
    for _ in 0..240 {
        summary = get_json(router, "/api/v1/works/2").await["summary"].clone();
        if summary["now"]["kind"] == "merged" && summary["pull"] == pull {
            break;
        }
        pass(250).await;
    }
    assert_eq!(summary["now"]["kind"], "merged", "{summary}");
    assert_eq!(summary["pull"], pull);
}

// An item ended as merged outside the engine shows as merged, and its window gives the pull request that merged it, not
// the one its own work made and the engine closed; its history says it, with the reason.
#[tokio::test(start_paused = true)]
async fn a_work_merged_outside_the_engine_is_given_the_pull_request_that_merged_it_and_not_its_own() {
    let running = with_repository(true);
    let router = &running.router;
    greeted(router).await;
    let own = json!({ "number": 7, "url": "https://github.com/o/r/pull/7" });
    assert_eq!(get_json(router, "/api/v1/works/2").await["summary"]["pull"], own);
    let asked = json!({
        "why": "Done in a session.",
        "changes": [{ "kind": "mergedOutside", "item": 2, "pull": 9 }],
    });
    assert_eq!(
        post(router, "/api/v1/items/changes", &asked).await,
        (StatusCode::OK, json!({ "changed": [true] }))
    );
    let outside = json!({ "number": 9, "url": "https://github.com/o/r/pull/9" });
    let mut page = Value::Null;
    for _ in 0..240 {
        page = get_json(router, "/api/v1/works/2").await;
        if page["summary"]["now"]["kind"] == "merged" && page["summary"]["pull"] == outside {
            break;
        }
        pass(250).await;
    }
    assert_eq!(page["summary"]["now"]["kind"], "merged", "{page}");
    assert_eq!(page["summary"]["pull"], outside);
    let steps = page["steps"].as_array().unwrap();
    let merged = steps
        .iter()
        .find(|s| s["kind"] == "mergedOutside")
        .expect("a merge outside");
    assert_eq!(merged["why"], "Done in a session.");
    assert!(steps.iter().all(|s| s["kind"] != "cancelled"), "it was not cancelled");
}

#[tokio::test(start_paused = true)]
async fn each_file_a_work_changed_and_the_diff_of_one_are_given_and_what_there_is_none_of_refused() {
    let repository = with_repository(false);
    let router = &repository.router;
    greeted(router).await;
    assert_eq!(
        get_json(router, "/api/v1/works/2/changes").await,
        json!({
            "base": "b0",
            "head": "h1",
            "files": [
                { "path": "logo.png", "added": 0, "removed": 0, "binary": true },
                { "path": "src/a.rs", "added": 10, "removed": 3, "binary": false },
            ],
        })
    );
    assert_eq!(
        get_json(router, "/api/v1/works/2/changes/diff?path=src%2Fa.rs").await,
        json!({
            "path": "src/a.rs",
            "diff": "--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1 @@\n-old\n+new",
            "cut": null,
        })
    );
    let none = StatusCode::NOT_FOUND;
    assert_eq!(
        refused(router, "/api/v1/works/2/changes/diff?path=src%2Fb.rs").await,
        (none, "W2 changed no file src/b.rs.".to_string())
    );
    assert_eq!(
        refused(router, "/api/v1/works/9/changes").await,
        (none, "There is no work W9.".to_string())
    );
    let (status, words) = refused(router, "/api/v1/works/2/changes/diff").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(words.starts_with("The file cannot be read: "), "{words}");
    // A carrier that keeps no repository has nothing to tell of a work.
    let scripted = running();
    greeted(&scripted.router).await;
    assert_eq!(
        refused(&scripted.router, "/api/v1/works/2/changes").await,
        (
            none,
            "W2 has no change to tell yet: its branch is not made.".to_string()
        )
    );
    let summary = get_json(&scripted.router, "/api/v1/works/2").await["summary"].clone();
    assert_eq!((&summary["changed"], &summary["pull"]), (&Value::Null, &Value::Null));
}

// Where git cannot say what a work changed, the routes that ask it answer 500 with the reason, and the work's summary is
// still given, with what its records say and nothing of what git would have said.
#[tokio::test(start_paused = true)]
async fn where_git_cannot_say_what_a_work_changed_its_routes_answer_500_and_its_summary_is_given_without_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(trial_script()).carriers(&crate::routes::projects());
    carriers.acts = Arc::new(NoGit {
        acts: carriers.acts.clone(),
    });
    let running = running_carried(Box::new(store), dir, carriers);
    let router = &running.router;
    greeted(router).await;
    let summary = get_json(router, "/api/v1/works/2").await["summary"].clone();
    assert_eq!((&summary["changed"], &summary["pull"]), (&Value::Null, &Value::Null));
    assert_eq!(summary["number"], 2, "{summary}");
    // Why git could not say is in the summary, for the page to say where git's account would stand.
    assert_eq!(summary["lookFailed"], "git is not there", "{summary}");
    let broken = StatusCode::INTERNAL_SERVER_ERROR;
    let said = "It cannot be shown: git is not there.".to_string();
    assert_eq!(refused(router, "/api/v1/works/2/changes").await, (broken, said.clone()));
    assert_eq!(
        refused(router, "/api/v1/works/2/changes/diff?path=src%2Fa.rs").await,
        (broken, said)
    );
}
