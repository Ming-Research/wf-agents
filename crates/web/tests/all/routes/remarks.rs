//! The architect's remarks on the questions put to the owner: written through the acts of a work, given on its page
//! with the question, refused where they are not of what the owner is asked now, and missed by `wait` until they are
//! written.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::http::StatusCode;
use engine::{Ask, Came, Handed, Question, Spent, Way};
use serde_json::{Value, json};
use service::{Round, RoundReply, Rounds};
use store::Store;

use crate::routes::acts::{replying, trial_with_messages};
use crate::routes::{Running, START, add_item, get_json, levels, pass, post, post_as, running_compiled};

const ACTS: &str = "/api/v1/works/2/acts";

/// A question, which the plan waits for or not, with two options, the first recommended.
pub(super) fn asked(name: &str, waits: bool) -> Question {
    let way = |does: &str| Way {
        does: does.to_string(),
        follows: "it takes less".to_string(),
    };
    Question::Asked {
        name: name.to_string(),
        waits,
        recommends: Some(1),
        ask: format!("What of {name}?"),
        options: vec![way("the short way"), way("the long way")],
        about: None,
        reasons: Default::default(),
    }
}

fn withdrawn(name: &str) -> Question {
    Question::Withdrawn {
        name: name.to_string(),
        why: "The request settles it.".to_string(),
    }
}

/// The rounds of the plan. A run the owner's message to its line began replies to it first, with the tool
/// `conversation`, and asks nothing else; every other run ends as it is given with these questions beside its plan, the
/// run the reply's result begins among them. A round past the last, and one of any other cell, stays under way.
struct Asking(Mutex<VecDeque<Vec<Question>>>);

impl Rounds for Asking {
    fn give(&self, round: Round, reply: RoundReply) {
        if round.cell.id.as_str() != "plan" {
            return;
        }
        let began = (round.kept.records.started_of(round.run)).expect("a round's run has begun");
        let by_message = (began.because.iter()).any(
            |why| matches!(why, decide::Cause::Changed { block, .. } if block.as_str() == "engineer_owner_messages"),
        );
        if by_message && matches!(round.given, work::Given::Task) {
            let answer = Ask::Tool {
                name: "conversation".to_string(),
                input: json!({ "to": "owner", "text": "Looked again." }).to_string(),
            };
            reply.ended(Came::asks(vec![answer]), Spent::NOTHING);
            return;
        }
        let Some(questions) = self.0.lock().unwrap().pop_front() else {
            return;
        };
        let plan = Handed {
            block: "plan".into(),
            content: format!("The plan of run {}", round.run.0),
            matters: true,
            value: None,
        };
        let mut came = Came::hands_in(vec![plan]);
        came.said.questions = questions;
        reply.ended(came, Spent::NOTHING);
    }

    fn stop(&self, _: Round, reply: RoundReply) {
        reply.ended(Came::default(), Spent::NOTHING);
    }
}

/// The work of an item the owner follows, let on a second after the start, whose plan asks these questions, a list for
/// each of its rounds, the first as it is let on.
pub(super) async fn asking(rounds: Vec<Vec<Question>>) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (flow, script) = trial_with_messages();
    let mut carriers = replying(script);
    carriers.agents = Arc::new(Asking(Mutex::new(rounds.into())));
    let bound = web::items_cache::BOUND_MS;
    let (running, _, _) = running_compiled(Box::new(store), dir, carriers, flow, levels(), bound);
    let item = json!({
        "title": "Greet the user",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Greet the user, please.", "value": null }],
        "follow": true,
    });
    assert_eq!(add_item(&running.router, &item).await.0, StatusCode::OK);
    pass(1000).await;
    let (status, body) = post(
        &running.router,
        "/api/v1/engine/acts",
        &json!({ "kind": "open", "item": 2 }),
    )
    .await;
    assert!(status.is_success(), "{body}");
    running
}

/// An act of the work, which must be taken.
async fn act(router: &Router, act: Value) {
    let (status, body) = post(router, ACTS, &act).await;
    assert!(status.is_success(), "{act}: {body}");
}

/// The owner says something to the plan, whose next run replies, and the run of the reply's result ends as it is given.
pub(super) async fn speaks(router: &Router) {
    let words = json!({ "kind": "say", "to": { "kind": "cell", "cell": "plan" }, "words": "Look again." });
    act(router, words).await;
}

/// The architect remarks this on the version of the question: the answer.
async fn remarks(router: &Router, question: &str, version: u64, text: &str) -> (StatusCode, Value) {
    let remark = json!({ "kind": "remark", "question": question, "version": version, "text": text });
    post(router, ACTS, &remark).await
}

/// The question of this name as the work's page gives it: its latest version and its remark.
async fn question(router: &Router, name: &str) -> (Value, Value) {
    let page = get_json(router, "/api/v1/works/2").await;
    let question = (page["questions"].as_array().unwrap().iter())
        .find(|q| q["name"] == name)
        .unwrap_or_else(|| panic!("no question {name}: {page}"));
    (question["version"].clone(), question["remark"].clone())
}

/// The questions `wait` says have no remark, of each line that says so: their names and versions.
fn missed(answer: &Value) -> Vec<Vec<(String, u64)>> {
    (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["kind"] == "unremarked")
        .map(|line| {
            (line["questions"].as_array().unwrap().iter())
                .map(|q| (q["name"].as_str().unwrap().to_string(), q["version"].as_u64().unwrap()))
                .collect()
        })
        .collect()
}

/// The questions `wait` says have no remark now.
async fn missed_now(router: &Router) -> Vec<Vec<(String, u64)>> {
    missed(&get_json(router, "/api/v1/attention").await)
}

/// What the items say of the work that the page counts and marks: what it waits on the owner for, how many questions
/// may be answered ahead, and what is new.
async fn counted(router: &Router) -> Value {
    let work = get_json(router, "/api/v1/items").await["items"][1]["work"].clone();
    json!({ "waits": work["waits"], "ahead": work["ahead"], "news": work["news"], "unreadMessages": work["unreadMessages"], "now": work["now"] })
}

// Reference: the routes' own words and principle one-count-of-what-waits: the page gives a question's remark with the
// version it is on, when it was written and its text whole, and the latest written stands; writing one changes nothing
// that the page counts, marks or shows the work waiting for. A remark on a version before the question was asked anew
// is still given, with that version, so that the page can mute it. Fails where the page gives none, gives another
// version or time, or where a remark counts as new, answers the question or ends a wait. Paused time: the question is
// asked as the work is let on, a second in.
#[tokio::test(start_paused = true)]
async fn a_remark_is_given_with_its_question_and_changes_nothing_the_page_counts() {
    let running = asking(vec![
        vec![asked("scope", true), asked("bench", false)],
        vec![asked("scope", true)],
    ])
    .await;
    let router = &running.router;
    pass(1000).await;
    assert_eq!(question(router, "scope").await, (json!(1), Value::Null));
    assert_eq!(question(router, "bench").await, (json!(2), Value::Null));
    let before = counted(router).await;
    assert_eq!(
        (&before["waits"][0]["key"], &before["ahead"]),
        (&json!("answer-scope"), &json!(1)),
        "{before}"
    );
    let taken = (StatusCode::NO_CONTENT, Value::Null);
    assert_eq!(remarks(router, "scope", 1, "建议选 1。\n\n它改得少。").await, taken);
    assert_eq!(
        question(router, "scope").await.1,
        json!({ "version": 1, "at": START + 2000, "text": "建议选 1。\n\n它改得少。", "actor": "Owner" })
    );
    assert_eq!(question(router, "bench").await.1, Value::Null, "the other has none");
    pass(500).await;
    let again = json!({ "kind": "remark", "question": "scope", "version": 1, "text": "Take 2." });
    assert_eq!(post_as(router, ACTS, &again, Some("session:architect")).await, taken);
    assert_eq!(
        question(router, "scope").await.1,
        json!({ "version": 1, "at": START + 2500, "text": "Take 2.", "actor": { "Session": "architect" } }),
        "the last written stands"
    );
    assert_eq!(counted(router).await, before);
    // Asked anew, the question is of another version, and the remark still of the one before.
    speaks(router).await;
    pass(1000).await;
    assert_eq!(
        question(router, "scope").await,
        (
            json!(3),
            json!({ "version": 1, "at": START + 2500, "text": "Take 2.", "actor": { "Session": "architect" } })
        )
    );
}

// Reference: the refusals the act documents, each said with why over the interface: no such work, question or version,
// one withdrawn, one answered, a remark that says nothing, one on a work that has ended, and what is no act at all.
// Fails where one is taken, is refused as another or says otherwise what it is about.
#[tokio::test(start_paused = true)]
async fn a_remark_that_is_not_of_what_the_owner_is_asked_now_is_refused_with_why() {
    let running = asking(vec![
        vec![asked("scope", true), asked("bench", false), asked("later", false)],
        vec![asked("scope", true), withdrawn("bench")],
    ])
    .await;
    let router = &running.router;
    speaks(router).await;
    pass(1000).await;
    act(
        router,
        json!({ "kind": "answer", "question": "later", "version": 3, "option": 1 }),
    )
    .await;
    let refused = |words: &str| (StatusCode::UNPROCESSABLE_ENTITY, json!({ "error": words }));
    for (question, version, text, words) in [
        ("other", 1, "Take 1.", "The work has no question `other`."),
        (
            "scope",
            1,
            "Take 1.",
            "Version 1 of the question `scope` is not its latest, which is version 4: remark on that.",
        ),
        (
            "scope",
            9,
            "Take 1.",
            "Version 9 of the question `scope` is not its latest, which is version 4: remark on that.",
        ),
        ("scope", 4, " \n ", "A remark says nothing."),
        (
            "bench",
            2,
            "Take 1.",
            "The question `bench` was withdrawn, so it takes no remark.",
        ),
        (
            "later",
            3,
            "Take 1.",
            "The question `later` is answered already, with option 1, so it takes no remark.",
        ),
    ] {
        assert_eq!(
            remarks(router, question, version, text).await,
            refused(words),
            "{question}, {version}"
        );
    }
    for name in ["scope", "bench", "later"] {
        assert_eq!(question(router, name).await.1, Value::Null, "{name}");
    }
    let remark = json!({ "kind": "remark", "question": "scope", "version": 4, "text": "Take 1." });
    let (status, body) = post(router, "/api/v1/works/9/acts", &remark).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"], json!("There is no work W9."));
    for unread in [
        json!({ "kind": "remark", "question": "scope", "text": "Take 1." }),
        json!({ "kind": "remark", "question": "scope", "version": 4, "text": "Take 1.", "by": "owner" }),
    ] {
        let (status, body) = post(router, ACTS, &unread).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    }
    act(router, json!({ "kind": "cancel" })).await;
    assert_eq!(
        remarks(router, "scope", 4, "Take 1.").await,
        refused("The work has ended: no question of it waits for the owner.")
    );
}

// Reference: the module of `wait` (`web::attention`): of a work that has not ended, one line names each question the
// owner may answer, now or ahead, whose latest version has no remark, with that version and since when it was asked; a
// question leaves it once its remark is written, it is answered or it is withdrawn, comes back as it is asked anew, and
// the line is gone with the last of them and with the work's end. Fails where a question that holds the work or one to
// answer ahead is left out, where one stays after any of these, or where the line of an ended work stands. Paused time.
#[tokio::test(start_paused = true)]
async fn wait_names_each_question_with_no_remark_until_it_has_one_or_is_no_longer_to_be_answered() {
    let running = asking(vec![
        vec![asked("scope", true), asked("bench", false)],
        vec![asked("scope", true)],
        vec![withdrawn("bench"), asked("later", false)],
        vec![asked("last", false)],
    ])
    .await;
    let router = &running.router;
    pass(1000).await;
    let of = |name: &str, version: u64| (name.to_string(), version);
    let whole = get_json(router, "/api/v1/attention").await;
    let line = (whole["lines"].as_array().unwrap().iter())
        .find(|line| line["kind"] == "unremarked")
        .unwrap_or_else(|| panic!("no line: {whole}"));
    assert_eq!(
        *line,
        json!({
            "kind": "unremarked",
            "of": { "work": 2, "item": 2, "title": "Greet the user" },
            "since": START + 1000,
            "questions": [
                { "name": "bench", "version": 2, "since": START + 1000 },
                { "name": "scope", "version": 1, "since": START + 1000 },
            ],
        })
    );
    // Written on one, the other alone is left; written on both, none.
    assert_eq!(remarks(router, "scope", 1, "Take 1.").await.0, StatusCode::NO_CONTENT);
    assert_eq!(missed_now(router).await, [[of("bench", 2)]]);
    // Asked anew, the question comes back with its new version, as something new to a mark that had seen the line.
    let marked = get_json(router, "/api/v1/attention").await["mark"].clone();
    speaks(router).await;
    pass(1000).await;
    let path = format!("/api/v1/attention?since={}", marked.as_str().unwrap());
    let anew = get_json(router, &path).await;
    assert_eq!(anew["whole"], json!(false), "{anew}");
    assert_eq!(missed(&anew), [[of("bench", 2), of("scope", 3)]], "{anew}");
    assert_eq!(
        remarks(router, "scope", 3, "Take 1 still.").await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(missed_now(router).await, [[of("bench", 2)]]);
    // Withdrawn, it is gone, and the one asked with that return stands in its place.
    speaks(router).await;
    pass(1000).await;
    assert_eq!(missed_now(router).await, [[of("later", 5)]]);
    // Answered, it is gone, and no line is left.
    act(
        router,
        json!({ "kind": "answer", "question": "later", "version": 5, "option": 1 }),
    )
    .await;
    assert_eq!(missed_now(router).await, Vec::<Vec<(String, u64)>>::new());
    // A work that has ended has no line, whatever questions it ended with.
    speaks(router).await;
    pass(1000).await;
    assert_eq!(missed_now(router).await.len(), 1, "another was asked");
    act(router, json!({ "kind": "cancel" })).await;
    assert_eq!(missed_now(router).await, Vec::<Vec<(String, u64)>>::new());
}

// A request held open is answered as a question is asked anew, not when its time has passed, and as no remark is
// missing any more it is not answered for that. Fails where a new version of a question wakes no held request.
#[tokio::test(start_paused = true)]
async fn a_request_held_open_is_answered_as_a_question_is_asked_anew() {
    let running = asking(vec![vec![asked("scope", true)], vec![asked("scope", true)]]).await;
    let router = running.router.clone();
    pass(1000).await;
    assert_eq!(remarks(&router, "scope", 1, "Take 1.").await.0, StatusCode::NO_CONTENT);
    let marked = get_json(&router, "/api/v1/attention").await["mark"].clone();
    let path = format!("/api/v1/attention?since={}&wait=200", marked.as_str().unwrap());
    let asking = router.clone();
    let held = tokio::spawn(async move { get_json(&asking, &path).await });
    pass(1000).await;
    assert!(!held.is_finished(), "answered with nothing new");
    speaks(&router).await;
    pass(100).await;
    assert!(held.is_finished(), "a question asked anew woke no held request");
    let answer = held.await.unwrap();
    assert_eq!(missed(&answer), [[("scope".to_string(), 2)]], "{answer}");
}

// The overseer answers a question of a work with why: the page gives the answer as the overseer's with that reason,
// which `wf-agents show` reads. Fails where the reason is not kept or the answer reads as another maker's.
#[tokio::test(start_paused = true)]
async fn an_answer_given_with_why_is_kept_and_given_with_its_maker() {
    let running = asking(vec![vec![asked("scope", true)]]).await;
    let router = &running.router;
    pass(1000).await;
    let answer =
        json!({ "kind": "answer", "question": "scope", "version": 1, "option": 1, "why": "The owner said so." });
    assert_eq!(
        post_as(router, ACTS, &answer, Some("session:overseer")).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let page = get_json(router, "/api/v1/works/2").await;
    let q = (page["questions"].as_array().unwrap().iter())
        .find(|q| q["name"] == "scope")
        .unwrap_or_else(|| panic!("no question: {page}"));
    assert_eq!(q["answer"]["why"], json!("The owner said so."), "{page}");
    assert_eq!(q["answer"]["actor"], json!({ "Session": "overseer" }), "{page}");
}

// Reference: `wf-agents show` and the page say who added an item, who answered a question and who remarked on it, each
// as it was kept: the add and an answer of the owner's page are the owner's, an answer a session gave is that session's;
// and each answer names the version of its cell's questions the engine wrote with it. Fails where the add, the answer or
// the remark reads as another maker or none, or an answer names no write or another place.
#[tokio::test(start_paused = true)]
async fn the_add_an_answer_and_a_remark_are_given_with_who_made_them() {
    let running = asking(vec![vec![asked("scope", true), asked("bench", false)]]).await;
    let router = &running.router;
    pass(1000).await;
    let record = get_json(router, "/api/v1/works/2/record").await;
    assert_eq!(record["first"]["by"], json!("Owner"), "{record}");
    let taken = (StatusCode::NO_CONTENT, Value::Null);
    let answer = |question: &str, version: u64| json!({ "kind": "answer", "question": question, "version": version, "option": 1 });
    assert_eq!(
        post_as(router, ACTS, &answer("scope", 1), Some("session:assistant")).await,
        taken
    );
    pass(500).await;
    assert_eq!(post(router, ACTS, &answer("bench", 2)).await, taken);
    let page = get_json(router, "/api/v1/works/2").await;
    let actor = |name: &str| {
        let q = (page["questions"].as_array().unwrap().iter())
            .find(|q| q["name"] == name)
            .unwrap_or_else(|| panic!("no question {name}: {page}"));
        q["answer"]["actor"].clone()
    };
    assert_eq!(actor("scope"), json!({ "Session": "assistant" }));
    assert_eq!(actor("bench"), json!("Owner"));
    // Each answer names the version of its cell's questions the engine wrote with it, at the place right after it, a
    // step of the work's history: what a row names the answer's question by in whichever part of the history it is.
    for (name, time) in [("scope", START + 2000), ("bench", START + 2500)] {
        let q = (page["questions"].as_array().unwrap().iter())
            .find(|q| q["name"] == name)
            .unwrap();
        let at = q["answer"]["at"].as_u64().expect("the answer's place");
        assert_eq!(q["answer"]["time"], json!(time), "{name}");
        assert_eq!(q["answer"]["wrote"], json!(at + 1), "{name}");
        let wrote = (page["steps"].as_array().unwrap().iter())
            .find(|step| step["at"] == json!(at + 1))
            .unwrap_or_else(|| panic!("no step at {}: {page}", at + 1));
        assert_eq!(wrote["kind"], "wrote", "{name}");
    }
}
