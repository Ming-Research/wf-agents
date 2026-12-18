//! `GET /api/v1/works/{work}/runs/{run}/rounds/{number}/told`: what a round was told and what came back of it, as
//! its carrier kept them; `.../doing`: what its agent did from its start, and `.../doing/stream`, the same as it comes;
//! and `GET /api/v1/works/{work}/lines/{line}/sessions/{session}/system`: the system prompt a session began with.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use decide::{RunId, Seq};
use http_body_util::BodyExt;
use serde_json::json;
use service::{Back, Doing, Doings, Mark, Returned, Round, RoundReply, Rounds, Scripted, Told, Try};
use store::{Store, WorkNumber};
use tower::ServiceExt;
use work::{Fill, RanOn};

use crate::routes::{
    Running, add_item, get_json, greeted, pass, post, refused, running, running_carried, trial_script,
};

/// The script's agents, keeping for each round, by its work, run and number, what it is said here to have been told
/// and what its agent was seen doing, and the system prompt of the engineer's first session of the first work.
struct Keeping {
    agents: Arc<dyn Rounds>,
    kept: BTreeMap<(u64, u64, usize), Told>,
    /// The number of the try of the first round that says what it ran on and what was filled into its session.
    attempt: usize,
    doing: BTreeMap<(u64, u64, usize), Vec<(usize, Doing)>>,
}

/// The system prompt [`Keeping`] kept of the engineer's first session of the first work.
const SYSTEM: &str = "# How you work here\n\nYou are an engineer.";

impl Rounds for Keeping {
    fn give(&self, round: Round, reply: RoundReply) {
        // A try of the first round says what it ran on, as a real carrier does.
        if (round.work.0, round.run.0, round.number) == (2, 1, 1) {
            reply.teller().ran_on(
                self.attempt,
                RanOn {
                    program: "claude".to_string(),
                    level: "3".to_string(),
                    model: "claude-opus-5-5".to_string(),
                    effort: Some("high".to_string()),
                    directory: None,
                    account: None,
                },
            );
            let request = Fill::Whole {
                block: "request".into(),
                version: Seq(3),
            };
            let fills = vec![Fill::part("task", "Write the plan from the request."), request];
            reply.teller().filled(self.attempt, fills);
        }
        self.agents.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.agents.stop(round, reply);
    }

    fn told(&self, work: WorkNumber, run: RunId, round: usize) -> Result<Told, String> {
        Ok(self.kept.get(&(work.0, run.0, round)).cloned().unwrap_or_default())
    }

    fn system(&self, work: WorkNumber, line: &str, session: u32) -> Result<Option<String>, String> {
        Ok(((work.0, line, session) == (2, "engineer", 0)).then(|| SYSTEM.to_string()))
    }

    fn doing(&self, work: WorkNumber, run: RunId, round: usize, from: Mark) -> Result<Doings, String> {
        let done = self.doing.get(&(work.0, run.0, round)).cloned().unwrap_or_default();
        Ok(Doings { done, next: from })
    }
}

/// The trial flow run with its script, its agents keeping what each round of `kept` was told.
fn keeping(kept: BTreeMap<(u64, u64, usize), Told>) -> Running {
    keeping_at(kept, 1)
}

/// As [`keeping`], the first round's try of this number saying what it ran on.
fn keeping_at(kept: BTreeMap<(u64, u64, usize), Told>, attempt: usize) -> Running {
    keeping_all(kept, attempt, BTreeMap::new())
}

/// As [`keeping_at`], the agent of each round of `doing` seen doing what it says.
fn keeping_all(
    kept: BTreeMap<(u64, u64, usize), Told>,
    attempt: usize,
    doing: BTreeMap<(u64, u64, usize), Vec<(usize, Doing)>>,
) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(trial_script()).carriers(&crate::routes::projects());
    carriers.agents = Arc::new(Keeping {
        agents: carriers.agents.clone(),
        kept,
        attempt,
        doing,
    });
    running_carried(Box::new(store), dir, carriers)
}

fn tried(message: &str, back: Back) -> Try {
    Try {
        message: message.to_string(),
        cut: None,
        back,
        ran: None,
    }
}

#[tokio::test(start_paused = true)]
async fn a_round_is_given_each_try_with_what_came_back() {
    let back = Returned {
        text: Some("I asked the owner.".to_string()),
        structured: Some("{\n  \"asks\": []\n}".to_string()),
        printed: vec![
            ("num_turns".to_string(), 3.into()),
            ("duration_ms".to_string(), 1500.into()),
            ("modelUsage".to_string(), "a-model".into()),
            ("cache_creation_input_tokens".to_string(), 9090.into()),
        ],
    };
    let told = Told {
        tries: vec![
            Try {
                message: "# Task".to_string(),
                cut: Some(2_000_000),
                back: Back::Unreadable("it is not a result: EOF".to_string()),
                ran: None,
            },
            tried(
                "# Task\n\nPlan, again.",
                Back::Failed("API Error: 529 Overloaded".to_string()),
            ),
            tried("# Task\n\nPlan, a third time.", Back::Returned(back)),
        ],
        left_out: 2,
    };
    let running = keeping(BTreeMap::from([((2, 1, 1), told)]));
    greeted(&running.router).await;
    assert_eq!(
        get_json(&running.router, "/api/v1/works/2/runs/1/rounds/1/told").await,
        json!({
            "tries": [
                {
                    "message": "# Task",
                    "cut": 2_000_000,
                    "back": { "kind": "unreadable", "why": "it is not a result: EOF" },
                    "ran": { "level": "3", "model": "claude-opus-5-5", "effort": "high" },
                },
                {
                    "message": "# Task\n\nPlan, again.",
                    "cut": null,
                    "back": { "kind": "failed", "why": "API Error: 529 Overloaded" },
                    "ran": null,
                },
                {
                    "message": "# Task\n\nPlan, a third time.",
                    "cut": null,
                    "back": {
                        "kind": "returned",
                        "text": "I asked the owner.",
                        "structured": "{\n  \"asks\": []\n}",
                        "printed": [
                            ["num_turns", 3],
                            ["duration_ms", 1500],
                            ["modelUsage", "a-model"],
                            ["cache_creation_input_tokens", 9090],
                        ],
                    },
                    "ran": null,
                },
            ],
            "leftOut": 2,
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_try_is_given_what_the_record_of_its_number_says_it_ran_on_or_else_what_its_carrier_kept() {
    // The first try was kept before tries were recorded, and its carrier read what it ran on from beside it; the
    // second is recorded.
    let before = RanOn {
        program: "claude".to_string(),
        level: "2".to_string(),
        model: "claude-sonnet-5-5".to_string(),
        effort: None,
        directory: None,
        account: None,
    };
    let told = Told {
        tries: vec![
            Try {
                ran: Some(before),
                ..tried("# Task", Back::Failed("API Error: 529 Overloaded".to_string()))
            },
            tried("# Task, again", Back::Nothing),
        ],
        left_out: 0,
    };
    let running = keeping_at(BTreeMap::from([((2, 1, 1), told)]), 2);
    greeted(&running.router).await;
    let got = get_json(&running.router, "/api/v1/works/2/runs/1/rounds/1/told").await;
    assert_eq!(
        got["tries"][0]["ran"],
        json!({ "level": "2", "model": "claude-sonnet-5-5", "effort": null })
    );
    assert_eq!(
        got["tries"][1]["ran"],
        json!({ "level": "3", "model": "claude-opus-5-5", "effort": "high" })
    );
}

#[tokio::test(start_paused = true)]
async fn a_round_under_way_is_given_its_message_and_nothing_back() {
    let told = Told {
        tries: vec![tried("The owner answered.", Back::Nothing)],
        left_out: 0,
    };
    let running = keeping(BTreeMap::from([((2, 1, 4), told)]));
    let router = &running.router;
    greeted(router).await;
    let answer = json!({ "kind": "goOn", "halt": 2 });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &answer).await.0,
        StatusCode::NO_CONTENT
    );
    // The plan's run, let go on, has its fourth round under way for a second and a half.
    pass(100).await;
    assert_eq!(
        get_json(router, "/api/v1/works/2").await["summary"]["now"]["kind"],
        "round"
    );
    assert_eq!(
        get_json(router, "/api/v1/works/2/runs/1/rounds/4/told").await,
        json!({
            "tries": [{ "message": "The owner answered.", "cut": null, "back": { "kind": "nothing" }, "ran": null }],
            "leftOut": 0,
        })
    );
}

/// The script's agents, whose `told` counts its calls and waits at the barrier before it answers.
struct Waiting {
    agents: Arc<dyn Rounds>,
    calls: Arc<AtomicUsize>,
    barrier: Arc<Barrier>,
}

impl Rounds for Waiting {
    fn give(&self, round: Round, reply: RoundReply) {
        self.agents.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.agents.stop(round, reply);
    }

    fn told(&self, _: WorkNumber, _: RunId, _: usize) -> Result<Told, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.barrier.wait();
        Ok(Told::default())
    }
}

#[tokio::test(start_paused = true)]
async fn what_a_round_was_told_is_read_off_the_loop_and_only_for_a_round_there_is() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(trial_script()).carriers(&crate::routes::projects());
    let (calls, barrier) = (Arc::new(AtomicUsize::new(0)), Arc::new(Barrier::new(2)));
    carriers.agents = Arc::new(Waiting {
        agents: carriers.agents.clone(),
        calls: calls.clone(),
        barrier: barrier.clone(),
    });
    let running = running_carried(Box::new(store), dir, carriers);
    let router = running.router.clone();
    greeted(&router).await;
    let reading = tokio::spawn({
        let router = router.clone();
        async move { get_json(&router, "/api/v1/works/2/runs/1/rounds/1/told").await }
    });
    while calls.load(Ordering::SeqCst) == 0 {
        tokio::task::yield_now().await;
    }
    // While the carrier reads, the loop answers.
    assert_eq!(get_json(&router, "/api/v1/works/2").await["summary"]["number"], 2);
    // A round the records lack never reaches the carrier.
    assert_eq!(
        refused(&router, "/api/v1/works/2/runs/1/rounds/7/told").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    barrier.wait();
    assert_eq!(reading.await.unwrap(), json!({ "tries": [], "leftOut": 0 }));
}

#[tokio::test(start_paused = true)]
async fn a_round_its_carrier_kept_nothing_of_is_given_no_try() {
    let running = running();
    greeted(&running.router).await;
    assert_eq!(
        get_json(&running.router, "/api/v1/works/2/runs/1/rounds/1/told").await,
        json!({ "tries": [], "leftOut": 0 })
    );
}

#[tokio::test(start_paused = true)]
async fn a_round_there_is_none_of_is_refused_with_why() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let none = StatusCode::NOT_FOUND;
    assert_eq!(
        refused(router, "/api/v1/works/9/runs/1/rounds/1/told").await,
        (none, "There is no work W9.".to_string())
    );
    assert_eq!(
        refused(router, "/api/v1/works/2/runs/1/rounds/7/told").await,
        (none, "W2 has no round 7 of run 1.".to_string())
    );
    assert_eq!(
        refused(router, "/api/v1/works/2/runs/5/rounds/1/told").await,
        (none, "W2 has no round 1 of run 5.".to_string())
    );
    let (status, words) = refused(router, "/api/v1/works/2/runs/1/rounds/one/told").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(words.starts_with("The path cannot be read: "), "{words}");
}

#[tokio::test(start_paused = true)]
async fn a_round_is_given_each_try_with_what_it_ran_on_and_what_was_filled_into_its_session() {
    let running = keeping(BTreeMap::new());
    greeted(&running.router).await;
    let page = get_json(&running.router, "/api/v1/works/2").await;
    let run = (page["steps"].as_array().unwrap().iter())
        .find(|s| s["kind"] == "run" && s["run"] == 1)
        .expect("the plan's first run")
        .clone();
    let round = &run["rounds"][0];
    assert_eq!(round["session"], json!({ "line": "engineer", "number": 0 }));
    assert_eq!(
        round["tries"],
        json!([{
            "attempt": 1,
            "ran": { "level": "3", "model": "claude-opus-5-5", "effort": "high" },
            "filled": [[
                { "kind": "part", "part": "task" },
                // The request's first version, by its number among the request's versions.
                { "kind": "whole", "block": "request", "version": 1 },
            ]],
        }])
    );
}

#[tokio::test(start_paused = true)]
async fn what_the_agent_of_a_round_did_from_its_start_is_read_from_its_carrier_every_try_in_order() {
    let seen = vec![
        (
            1,
            Doing::Tool {
                name: "Bash".to_string(),
                on: Some("cargo test".to_string()),
            },
        ),
        (1, Doing::Said("The tests pass.".to_string())),
        (2, Doing::Compacting),
        (
            2,
            Doing::Tool {
                name: "StructuredOutput".to_string(),
                on: None,
            },
        ),
    ];
    let seeing = keeping_all(BTreeMap::new(), 1, BTreeMap::from([((2, 1, 1), seen)]));
    let router = &seeing.router;
    greeted(router).await;
    assert_eq!(
        get_json(router, "/api/v1/works/2/runs/1/rounds/1/doing").await,
        json!({
            "doing": [
                { "attempt": 1, "kind": "tool", "name": "Bash", "on": "cargo test" },
                { "attempt": 1, "kind": "said", "text": "The tests pass." },
                { "attempt": 2, "kind": "compacting" },
                { "attempt": 2, "kind": "tool", "name": "StructuredOutput", "on": null },
            ],
        })
    );
    // A round the records lack is refused; one whose carrier keeps nothing of it is given nothing.
    assert_eq!(
        refused(router, "/api/v1/works/2/runs/1/rounds/7/doing").await,
        (StatusCode::NOT_FOUND, "W2 has no round 7 of run 1.".to_string())
    );
    assert_eq!(
        refused(router, "/api/v1/works/9/runs/1/rounds/1/doing").await,
        (StatusCode::NOT_FOUND, "There is no work W9.".to_string())
    );
    let scripted = running();
    greeted(&scripted.router).await;
    assert_eq!(
        get_json(&scripted.router, "/api/v1/works/2/runs/1/rounds/1/doing").await,
        json!({ "doing": [] })
    );
}

/// The script's agents, whose agent of the first round of the first work is seen doing what `done` holds, read from
/// the mark on, the mark counting what was read.
struct Following {
    agents: Arc<dyn Rounds>,
    done: Arc<Mutex<Vec<(usize, Doing)>>>,
}

impl Rounds for Following {
    fn give(&self, round: Round, reply: RoundReply) {
        self.agents.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.agents.stop(round, reply);
    }

    fn doing(&self, work: WorkNumber, run: RunId, round: usize, from: Mark) -> Result<Doings, String> {
        if (work.0, run.0, round) != (2, 1, 1) {
            return Ok(Doings {
                done: Vec::new(),
                next: from,
            });
        }
        let done = self.done.lock().unwrap();
        let read = usize::try_from(from.at).unwrap();
        Ok(Doings {
            done: done[read..].to_vec(),
            next: Mark {
                attempt: 1,
                at: done.len() as u64,
            },
        })
    }
}

/// The next event of a stream, past the comments that keep it open; none once the stream has ended.
async fn next_event(body: &mut Body) -> Option<String> {
    loop {
        let frame = body.frame().await?.unwrap();
        let text = String::from_utf8(frame.into_data().unwrap().to_vec()).unwrap();
        if !text.starts_with(':') {
            return Some(text);
        }
    }
}

// The page that has a round open is sent each thing its agent does as it comes, every try in order from the round's
// start, and once the round has ended and all it did was sent, the end, after which the stream ends.
#[tokio::test(start_paused = true)]
async fn what_a_rounds_agent_does_is_sent_as_it_comes_to_the_page_following_it_and_then_its_end() {
    let done = Arc::new(Mutex::new(vec![
        (
            1,
            Doing::Tool {
                name: "Bash".to_string(),
                on: Some("cargo test".to_string()),
            },
        ),
        (2, Doing::Said("Again.".to_string())),
    ]));
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(trial_script()).carriers(&crate::routes::projects());
    carriers.agents = Arc::new(Following {
        agents: carriers.agents.clone(),
        done: done.clone(),
    });
    let running = running_carried(Box::new(store), dir, carriers);
    let router = &running.router;
    let item = json!({
        "title": "Greet the user",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Greet the user, please.", "value": null }],
    });
    assert_eq!(add_item(router, &item).await.0, StatusCode::OK);
    let resumed = post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 })).await;
    assert_eq!(resumed.0, StatusCode::NO_CONTENT);
    // The plan's first round is under way for a second and a half.
    pass(100).await;
    let path = "/api/v1/works/2/runs/1/rounds/1/doing/stream";
    let request = Request::builder().uri(path).body(Body::empty()).unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "text/event-stream");
    let mut body = response.into_body();
    let event = |kind: &str, data: serde_json::Value| Some(format!("event: {kind}\ndata: {data}\n\n"));
    assert_eq!(
        next_event(&mut body).await,
        event(
            "done",
            json!({ "attempt": 1, "kind": "tool", "name": "Bash", "on": "cargo test" })
        )
    );
    assert_eq!(
        next_event(&mut body).await,
        event("done", json!({ "attempt": 2, "kind": "said", "text": "Again." }))
    );
    // What the agent does next is sent as it comes.
    done.lock().unwrap().push((2, Doing::Compacting));
    assert_eq!(
        next_event(&mut body).await,
        event("done", json!({ "attempt": 2, "kind": "compacting" }))
    );
    assert_eq!(next_event(&mut body).await, event("end", json!({})));
    assert_eq!(next_event(&mut body).await, None, "the stream ends with the round");
    // A round the records lack is refused before any stream opens.
    assert_eq!(
        refused(router, "/api/v1/works/2/runs/1/rounds/7/doing/stream").await,
        (StatusCode::NOT_FOUND, "W2 has no round 7 of run 1.".to_string())
    );
}

#[tokio::test(start_paused = true)]
async fn the_system_prompt_a_session_began_with_is_given_by_the_session_s_number_as_the_records_count_it() {
    let running = keeping(BTreeMap::new());
    let router = &running.router;
    greeted(router).await;
    assert_eq!(
        get_json(router, "/api/v1/works/2/lines/engineer/sessions/0/system").await,
        json!({ "line": "engineer", "session": 0, "text": SYSTEM })
    );
    let none = StatusCode::NOT_FOUND;
    for (path, words) in [
        (
            "/api/v1/works/2/lines/engineer/sessions/1/system",
            "W2 kept no system prompt of session 1 of engineer.",
        ),
        (
            "/api/v1/works/2/lines/reviewer/sessions/0/system",
            "W2 kept no system prompt of session 0 of reviewer.",
        ),
        (
            "/api/v1/works/9/lines/engineer/sessions/0/system",
            "There is no work W9.",
        ),
    ] {
        assert_eq!(refused(router, path).await, (none, words.to_string()), "{path}");
    }
}

/// The script's agents, whose carrier reads what the agent of the first round of the first work did, and what a round
/// was told, until `fails` is set, and then cannot read what it kept.
struct Unreadable {
    agents: Arc<dyn Rounds>,
    fails: Arc<AtomicBool>,
}

/// Why the carrier of [`Unreadable`] cannot read what it kept, as a carrier says it: the file named from the data
/// directory.
const UNREADABLE: &str = "rounds/2/1-1.stream.jsonl: Is a directory (os error 21)";

impl Rounds for Unreadable {
    fn give(&self, round: Round, reply: RoundReply) {
        self.agents.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.agents.stop(round, reply);
    }

    fn told(&self, _: WorkNumber, _: RunId, _: usize) -> Result<Told, String> {
        match self.fails.load(Ordering::SeqCst) {
            true => Err(UNREADABLE.to_string()),
            false => Ok(Told::default()),
        }
    }

    fn doing(&self, _: WorkNumber, _: RunId, _: usize, from: Mark) -> Result<Doings, String> {
        if self.fails.load(Ordering::SeqCst) {
            return Err(UNREADABLE.to_string());
        }
        let done = [(1, Doing::Said("Hi.".to_string()))];
        let read = usize::try_from(from.at).unwrap();
        Ok(Doings {
            done: done[read..].to_vec(),
            next: Mark { attempt: 1, at: 1 },
        })
    }
}

// What a round kept that its carrier cannot read is said by each route that reads it, in the words the carrier gave,
// as a fault of the engine and not as a round there is none of: what it was told and what its agent did give a 500,
// and a page following the round is sent one `failed` with why, after which the stream ends, and told before any
// stream opens where it fails from the start. Fails where a fault of the carrier reads as no round, an empty round or a
// stream that goes on.
#[tokio::test(start_paused = true)]
async fn what_a_round_kept_that_its_carrier_cannot_read_is_said_by_every_route_that_reads_it() {
    let fails = Arc::new(AtomicBool::new(false));
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(trial_script()).carriers(&crate::routes::projects());
    carriers.agents = Arc::new(Unreadable {
        agents: carriers.agents.clone(),
        fails: fails.clone(),
    });
    let running = running_carried(Box::new(store), dir, carriers);
    let router = &running.router;
    let item = json!({
        "title": "Greet the user",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Greet the user, please.", "value": null }],
    });
    assert_eq!(add_item(router, &item).await.0, StatusCode::OK);
    let resumed = post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 })).await;
    assert_eq!(resumed.0, StatusCode::NO_CONTENT);
    pass(100).await;
    // A page following the round is sent what its agent did, and then, as the carrier can read no more, why.
    let path = "/api/v1/works/2/runs/1/rounds/1/doing/stream";
    let request = Request::builder().uri(path).body(Body::empty()).unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let mut body = response.into_body();
    let event = |kind: &str, data: serde_json::Value| Some(format!("event: {kind}\ndata: {data}\n\n"));
    assert_eq!(
        next_event(&mut body).await,
        event("done", json!({ "attempt": 1, "kind": "said", "text": "Hi." }))
    );
    fails.store(true, Ordering::SeqCst);
    assert_eq!(
        next_event(&mut body).await,
        event("failed", json!({ "error": UNREADABLE }))
    );
    assert_eq!(
        next_event(&mut body).await,
        None,
        "the stream ends once it has said why"
    );
    // A route that reads the round whole, or opens a stream, says it at once.
    let cannot = (
        StatusCode::INTERNAL_SERVER_ERROR,
        format!("It cannot be shown: {UNREADABLE}."),
    );
    for route in ["told", "doing", "doing/stream"] {
        let path = format!("/api/v1/works/2/runs/1/rounds/1/{route}");
        assert_eq!(refused(router, &path).await, cannot, "{route}");
    }
}
