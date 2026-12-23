//! The talk between the owner and the architect in each item: said and read through the routes, listed with what is
//! unanswered first among the items the owner follows, refused where a message cannot be kept, new to the owner where
//! the architect said it, and told to the pages as a change of the item's work.

use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};
use service::Scripted;
use std::sync::Arc;
use store::{Storage, Store};
use tokio::sync::broadcast::error::TryRecvError;

use crate::routes::{
    START, add_item, get_json, levels, pass, post, post_as, post_text, projects, refused, running, running_kept, times,
    trial_dir, trial_flow, trial_has, trial_script,
};

/// An item of the trial flow, of this project, added held: no work of it is going on.
fn item(title: &str, project: &str) -> Value {
    json!({
        "title": title,
        "dependsOn": [],
        "project": project,
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Please.", "value": null }],
    })
}

/// Adds the item, under a home of its own, and says what number it was given: the home has the number before it.
async fn added(router: &Router, title: &str, project: &str) -> u64 {
    let (status, body) = add_item(router, &item(title, project)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["item"].as_u64().unwrap()
}

/// Says this in the item's talk, from this side, as having read up to this message; the answer.
async fn says(router: &Router, item: u64, from: &str, after: u64, text: &str) -> (StatusCode, Value) {
    let to = if from == "owner" { "architect" } else { "owner" };
    let body = json!({ "to": to, "after": after, "text": text });
    // The side is not said: it follows from who says it, the owner on the owner's, a session on the architect's.
    let actor = if from == "owner" { "owner" } else { "session:architect" };
    post_as(router, &format!("/api/v1/items/{item}/talk"), &body, Some(actor)).await
}

/// The owner follows the item of this work, as the page asks it.
async fn follows(router: &Router, work: u64) {
    let (status, body) = post(
        router,
        &format!("/api/v1/works/{work}/acts"),
        &json!({ "kind": "follow" }),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
}

/// The items the list gives, in its order.
fn items_of(page: &Value) -> Vec<u64> {
    (page["talks"].as_array().unwrap().iter())
        .map(|row| row["item"].as_u64().unwrap())
        .collect()
}

// An item whose work has not begun has a talk: what each side says is kept in order with its number, who said it and how
// far it had read, listed with how the talk stands and read a page at a time with which messages the other side has answered.
// Fails where a talk needs a work that goes on, or where an answer that read less than the talk holds answers the
// rest.
#[tokio::test(start_paused = true)]
async fn an_item_with_no_work_going_on_has_a_talk_that_is_said_listed_and_read_by_page() {
    let running = running();
    let router = &running.router;
    let item = added(router, "Greet the user", "trial").await;
    assert_eq!(get_json(router, "/api/v1/talks").await, json!({ "talks": [] }));
    pass(1000).await;
    assert_eq!(
        says(router, item, "owner", 0, "Why is it paused?").await,
        (StatusCode::OK, json!({ "n": 1 }))
    );
    pass(1000).await;
    assert_eq!(
        says(router, item, "owner", 0, "And the title?").await,
        (StatusCode::OK, json!({ "n": 2 }))
    );
    let page = get_json(router, "/api/v1/talks").await;
    assert_eq!(
        page,
        json!({ "talks": [{
            "item": 2,
            "title": "Greet the user",
            "project": "trial",
            "messages": 2,
            "last": "owner",
            "lastActor": "Owner",
            "lastAt": START + 2000,
            "owner": { "count": 2, "first": START + 1000, "last": START + 2000 },
            "architect": null,
        }] })
    );
    pass(1000).await;
    // The architect had read the first message when it answered: the second stays unanswered.
    assert_eq!(
        says(router, item, "architect", 1, "It waits for the owner.").await,
        (StatusCode::OK, json!({ "n": 3 }))
    );
    let talk = get_json(router, "/api/v1/items/2/talk").await;
    assert_eq!(
        talk,
        json!({
            "item": 2,
            "title": "Greet the user",
            "project": "trial",
            "latest": 3,
            "answered": { "owner": 1, "architect": 0 },
            "messages": [
                { "n": 1, "at": START + 1000, "from": "owner", "to": "architect", "actor": "Owner", "after": 0, "text": "Why is it paused?", "answered": true },
                { "n": 2, "at": START + 2000, "from": "owner", "to": "architect", "actor": "Owner", "after": 0, "text": "And the title?", "answered": false },
                { "n": 3, "at": START + 3000, "from": "architect", "to": "owner", "actor": { "Session": "architect" }, "after": 1, "text": "It waits for the owner.", "answered": false },
            ],
        })
    );
    // A page holds the latest messages below the number asked for, with how many the talk holds and how far each side
    // is answered; a page past the most is refused, as is a request the route cannot read.
    let numbers = |page: &Value| -> Vec<u64> {
        (page["messages"].as_array().unwrap().iter())
            .map(|m| m["n"].as_u64().unwrap())
            .collect()
    };
    let latest = get_json(router, "/api/v1/items/2/talk?count=2").await;
    assert_eq!((numbers(&latest), &latest["latest"]), (vec![2, 3], &json!(3)));
    let earlier = get_json(router, "/api/v1/items/2/talk?before=2").await;
    assert_eq!(numbers(&earlier), [1]);
    assert_eq!(earlier["answered"], json!({ "owner": 1, "architect": 0 }));
    for asked in [
        "/api/v1/items/2/talk?count=101",
        "/api/v1/items/2/talk?before=first",
        "/api/v1/items/2/talk?from=1",
    ] {
        let (status, words) = refused(router, asked).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{asked}: {words}");
    }
    let row = &get_json(router, "/api/v1/talks").await["talks"][0];
    assert_eq!(row["lastActor"], json!({ "Session": "architect" }));
    assert_eq!(
        row["owner"],
        json!({ "count": 1, "first": START + 2000, "last": START + 2000 })
    );
    assert_eq!(
        row["architect"],
        json!({ "count": 1, "first": START + 3000, "last": START + 3000 })
    );
}

// A page of a talk asked with nothing holds its latest eight messages, four exchanges of the owner's and the
// architect's, with how many the talk holds; the page before them holds the rest. Fails where the page is of another
// size, or of the earliest messages.
#[tokio::test(start_paused = true)]
async fn a_talks_page_asked_with_nothing_is_its_latest_eight_messages() {
    let running = running();
    let router = &running.router;
    let item = added(router, "Greet the user", "trial").await;
    for n in 1..=10u64 {
        let (status, body) = says(router, item, "owner", 0, &format!("message {n}")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    let numbers = |page: &Value| -> Vec<u64> {
        (page["messages"].as_array().unwrap().iter())
            .map(|m| m["n"].as_u64().unwrap())
            .collect()
    };
    let latest = get_json(router, &format!("/api/v1/items/{item}/talk")).await;
    assert_eq!(numbers(&latest), (3..=10).collect::<Vec<u64>>());
    assert_eq!(latest["latest"], json!(10));
    let before = get_json(router, &format!("/api/v1/items/{item}/talk?before=3")).await;
    assert_eq!(numbers(&before), [1, 2]);
}

#[tokio::test(start_paused = true)]
async fn a_talk_page_reads_its_recorded_author_without_the_engine_loop() {
    let (dir, mut driver) = super::look::opened();
    let home = super::look::home(&mut driver, "trial");
    let (item, number) = super::look::add(&mut driver, ("Greet the user", "trial", "Please."), &[home], &[]);
    let actor = work::Acted::by(work::Actor::Session("architect".to_string()));
    driver
        .happened_by(
            work::Time(START + 1),
            number,
            Some(&actor),
            engine::Event::Talked {
                to: work::talk::Who::Owner,
                who: work::talk::Who::Architect,
                after: 0,
                text: "Read me from the store.".to_string(),
            },
        )
        .unwrap();
    drop(driver);
    let file = dir.path().join("store.sqlite");
    let flow = flow::compile(&trial_flow(), &trial_has(&flow::Source::default())).unwrap();
    let (service, inbox) = service::Service::open(
        Box::new(Store::open(&file).unwrap()),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        Scripted::new(trial_script()).carriers(&projects()),
        Arc::new(service::TokioClock::new(work::Time(START + 2))),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    drop(inbox);
    let router = web::talks::router(service.handle(), web::talks::Talks::open(&file).unwrap());
    let page = get_json(&router, &format!("/api/v1/items/{}/talk", item.0)).await;
    assert_eq!(page["latest"], json!(1), "{page}");
    assert_eq!(
        page["messages"][0]["actor"],
        json!({ "Session": "architect" }),
        "{page}"
    );
    assert_eq!(page["messages"][0]["text"], json!("Read me from the store."), "{page}");
}

// Two questions in one talk are two waits. Quoting a question in a follow-up leaves it open, and choosing one option
// ends only that question's wait. The choice remains in its original message after the service reloads the work.
#[tokio::test(start_paused = true)]
async fn two_questions_in_one_talk_wait_independently_of_each_other_and_of_the_work() {
    let (dir, mut driver) = super::look::opened();
    let home = super::look::home(&mut driver, "trial");
    let (item, number) = super::look::add(&mut driver, ("Greet the user", "trial", "Please."), &[home], &[]);
    for ask in ["Which case should we study?", "Which result should we publish?"] {
        let question = serde_json::from_value(json!({
            "version": 1,
            "ask": ask,
            "options": [
                { "does": "Use the first", "follows": "One result is enough." },
                { "does": "Use both", "follows": "The comparison is kept." }
            ],
            "recommends": 1,
            "why": "The first is ready."
        }))
        .unwrap();
        driver
            .happened(work::Time(START), number, engine::Event::AskedInTalk { question })
            .unwrap();
    }
    drop(driver);
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (running, _, _) = running_kept(
        Box::new(store),
        dir,
        Scripted::new(trial_script()).carriers(&projects()),
        &trial_flow(),
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let work = format!("/api/v1/works/{}", number.0);
    let talk = format!("/api/v1/items/{}/talk", item.0);
    let acts = format!("{work}/acts");
    let waits = |page: &Value| page["summary"]["waits"].clone();
    let opened = get_json(router, &work).await;
    // Each wait says where its question stands in the conversation the page reads, which gives the question there.
    let conversation = get_json(router, &format!("/api/v1/items/{}/conversation", item.0)).await;
    let place = |n: u64| {
        let message = (conversation["messages"].as_array().unwrap().iter())
            .find(|m| m["n"] == n)
            .unwrap();
        assert_eq!(message["question"]["version"], 1, "{message}");
        message["place"].clone()
    };
    let expected = json!([
        {
            "key": "item-question-1",
            "why": "Which case should we study?",
            "ends": { "kind": "itemAnswer", "message": 1, "place": place(1) }
        },
        {
            "key": "item-question-2",
            "why": "Which result should we publish?",
            "ends": { "kind": "itemAnswer", "message": 2, "place": place(2) }
        }
    ]);
    assert_eq!(waits(&opened), expected);
    assert_eq!(
        says(router, item.0, "owner", 2, "What is ready?").await.0,
        StatusCode::OK
    );
    assert_eq!(waits(&get_json(router, &work).await), expected);

    let mut answer = json!({ "kind": "answerItemQuestion", "message": 1, "version": 2, "option": 1 });
    assert!(!post(router, &acts, &answer).await.0.is_success());
    answer["version"] = json!(1);
    assert!(
        !post_as(router, &acts, &answer, Some("session:architect"))
            .await
            .0
            .is_success()
    );
    assert_eq!(waits(&get_json(router, &work).await), expected);
    assert_eq!(post(router, &acts, &answer).await.0, StatusCode::NO_CONTENT);
    assert_eq!(post(router, &acts, &answer).await.0, StatusCode::NO_CONTENT);
    answer["option"] = json!(2);
    assert!(!post(router, &acts, &answer).await.0.is_success());

    let answered = get_json(router, &work).await;
    assert_eq!(waits(&answered), json!([expected[1]]));
    assert_eq!(answered["summary"]["now"], opened["summary"]["now"]);
    let page = get_json(router, &talk).await;
    assert_eq!(page["messages"][0]["question"]["answer"], json!(1));
    assert_eq!(page["messages"][0]["answered"], json!(true));
    assert_eq!(page["messages"][1]["answered"], json!(false));

    // The overseer answers the other for the owner, with why.
    let mut answer = json!({ "kind": "answerItemQuestion", "message": 2, "version": 1, "option": 1 });
    let (status, body) = post_as(router, &acts, &answer, Some("session:overseer")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    answer["why"] = json!("The owner said so.");
    // Another session does not answer for the owner.
    let (status, body) = post_as(router, &acts, &answer, Some("session:architect")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(
        post_as(router, &acts, &answer, Some("session:overseer")).await.0,
        StatusCode::NO_CONTENT
    );
    let page = get_json(router, &talk).await;
    assert_eq!(page["messages"][1]["answered"], json!(true));
    // The conversation says who answered, and why.
    let conversation = get_json(router, &format!("/api/v1/items/{}/conversation", item.0)).await;
    let question = &conversation["messages"][1]["question"];
    assert_eq!(
        question["answeredBy"],
        json!({ "Session": "overseer" }),
        "{conversation}"
    );
    assert_eq!(question["answeredWhy"], json!("The owner said so."), "{conversation}");
    let talked = get_json(router, &talk).await;
    assert_eq!(
        talked["messages"][1]["question"]["answeredWhy"],
        json!("The owner said so."),
        "{talked}"
    );
}

// The overseer answers a question of an item's talk by the command `answer` sends, its question named
// `item-question-N`, with why: it is kept as the overseer's with the reason. With no reason, or from another session,
// it is refused and the question stays open.
#[tokio::test(start_paused = true)]
async fn the_overseer_answers_a_talk_question_by_its_name_with_why_as_the_command_sends_it() {
    let (dir, mut driver) = super::look::opened();
    let home = super::look::home(&mut driver, "trial");
    let (item, number) = super::look::add(&mut driver, ("Greet the user", "trial", "Please."), &[home], &[]);
    let question = serde_json::from_value(json!({
        "version": 1,
        "ask": "Which case should we study?",
        "options": [
            { "does": "Use the first", "follows": "One result is enough." },
            { "does": "Use both", "follows": "The comparison is kept." }
        ],
        "recommends": 1,
        "why": "The first is ready."
    }))
    .unwrap();
    driver
        .happened(work::Time(START), number, engine::Event::AskedInTalk { question })
        .unwrap();
    drop(driver);
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (running, _, _) = running_kept(
        Box::new(store),
        dir,
        Scripted::new(trial_script()).carriers(&projects()),
        &trial_flow(),
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let acts = format!("/api/v1/works/{}/acts", number.0);
    let mut answer = json!({ "kind": "answer", "question": "item-question-1", "version": 1, "option": 2 });
    let (status, body) = post_as(router, &acts, &answer, Some("session:overseer")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    answer["why"] = json!("The owner said so.");
    let (status, body) = post_as(router, &acts, &answer, Some("session:architect")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (status, body) = post_as(router, &acts, &answer, Some("session:overseer")).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let conversation = get_json(router, &format!("/api/v1/items/{}/conversation", item.0)).await;
    let question = &conversation["messages"][0]["question"];
    assert_eq!(question["answer"], json!(2), "{conversation}");
    assert_eq!(
        question["answeredBy"],
        json!({ "Session": "overseer" }),
        "{conversation}"
    );
    assert_eq!(question["answeredWhy"], json!("The owner said so."), "{conversation}");
}

// The route accepts a version and option only. Two requests for the same deferral leave one answer, no release or
// worktree preparation, and a pause an ordinary scheduling pass still cannot lift.
#[tokio::test(start_paused = true)]
async fn a_start_choice_kept_paused_stays_protected_after_two_concurrent_requests() {
    let (dir, mut driver) = super::look::opened();
    let home = super::look::home(&mut driver, "trial");
    let (item, number) = super::look::add(&mut driver, ("Greet the user", "trial", "Please."), &[home], &[]);
    let question = serde_json::from_value(json!({
        "version": 1,
        "ask": "Should we start?",
        "options": [
            { "does": "Start work", "follows": "Begin the greeting.", "action": "resume" },
            { "does": "Keep paused", "follows": "Wait until the owner releases the work.", "action": "keep_paused" }
        ],
        "recommends": 2,
        "why": "The owner still has to review the material."
    }))
    .unwrap();
    driver
        .happened(work::Time(START), number, engine::Event::AskedInTalk { question })
        .unwrap();
    drop(driver);
    let file = dir.path().join("store.sqlite");
    let (running, _, _) = running_kept(
        Box::new(Store::open(&file).unwrap()),
        dir,
        Scripted::new(trial_script()).carriers(&projects()),
        &trial_flow(),
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let work = format!("/api/v1/works/{}", number.0);
    let acts = format!("{work}/acts");
    let before = get_json(router, &work).await;
    let conversation = get_json(router, &format!("/api/v1/items/{}/conversation", item.0)).await;
    // The answer starts the item or not, so it is not the overseer's to give.
    let delegated = json!({
        "kind": "answerItemQuestion", "message": 1, "version": 1, "option": 2, "why": "The owner said so."
    });
    let (status, body) = post_as(router, &acts, &delegated, Some("session:overseer")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        body["error"]
            .as_str()
            .is_some_and(|error| error.contains("whether the item starts")),
        "{body}"
    );
    assert_eq!(
        before["summary"]["waits"],
        json!([{
            "key": "item-question-1",
            "why": "Should we start?",
            "ends": { "kind": "itemAnswer", "message": 1, "starts": true, "place": conversation["messages"][0]["place"] }
        }])
    );
    let choose = json!({ "kind": "answerItemQuestion", "message": 1, "version": 1, "option": 2 });
    let (left, right) = tokio::join!(post(router, &acts, &choose), post(router, &acts, &choose));
    assert_eq!(left.0, StatusCode::NO_CONTENT, "{left:?}");
    assert_eq!(right.0, StatusCode::NO_CONTENT, "{right:?}");
    assert!(
        !post_as(router, &acts, &json!({"kind": "resume"}), Some("session:planner"))
            .await
            .0
            .is_success()
    );
    let after = get_json(router, &work).await;
    assert_eq!(after["summary"]["waits"], json!([]));
    assert_eq!(after["summary"]["now"], before["summary"]["now"]);
    let stored = Store::open(file).unwrap().load(number).unwrap();
    assert_eq!(stored.item_answers.len(), 1);
    assert!(stored.records.started.is_empty());
    assert!(stored.records.pauses.iter().all(|pause| pause.paused));
    let page = get_json(router, &format!("/api/v1/items/{}/talk", item.0)).await;
    assert_eq!(page["messages"][0]["question"]["answer"], json!(2));
}

// The list is read in the order the architect reads it: the items whose owner's words are unanswered first, the one that
// waited longest first, then the others, the newest talk first; with a project, only its items; and only the items the
// owner follows, an item where the owner spoke being followed for it (#556). Fails where an item with unanswered words
// stands behind one with none, where they are not oldest first, where another project's item is given, or where an item
// the owner does not follow is given.
#[tokio::test(start_paused = true)]
async fn the_list_gives_what_the_owner_said_unanswered_first_the_oldest_first_and_only_a_projects_with_one_named() {
    let running = running();
    let router = &running.router;
    let (one, two, three, four, five) = (
        added(router, "One", "trial").await,
        added(router, "Two", "other").await,
        added(router, "Three", "trial").await,
        added(router, "Four", "trial").await,
        added(router, "Five", "trial").await,
    );
    // The items the owner does not speak in are followed as the architect follows them; the fifth is not.
    follows(router, two).await;
    follows(router, four).await;
    says(router, five, "architect", 0, "Five, not followed.").await;
    pass(1000).await;
    says(router, three, "owner", 0, "Three first.").await;
    pass(1000).await;
    says(router, one, "owner", 0, "One second.").await;
    pass(1000).await;
    says(router, two, "architect", 0, "Two, from the architect.").await;
    pass(1000).await;
    says(router, four, "architect", 0, "Four, from the architect.").await;
    let page = get_json(router, "/api/v1/talks").await;
    assert_eq!(items_of(&page), [three, one, four, two], "{page}");
    assert_eq!(items_of(&get_json(router, "/api/v1/talks?project=other").await), [two]);
    assert_eq!(
        items_of(&get_json(router, "/api/v1/talks?project=trial").await),
        [three, one, four]
    );
    // The architect answers the oldest: it joins the others, the newest talk first.
    pass(1000).await;
    says(router, three, "architect", 1, "Answered.").await;
    assert_eq!(
        items_of(&get_json(router, "/api/v1/talks").await),
        [one, three, four, two]
    );
}

// A message that says nothing, one for an item there is none of, one that says it read more than the talk holds, and
// words the route cannot read, among them words that still name a side, which follows from who says it, are refused,
// with nothing kept. Fails where one is kept or is refused without saying why.
#[tokio::test(start_paused = true)]
async fn a_message_that_cannot_be_kept_is_refused_with_why_and_nothing_is_kept() {
    let running = running();
    let router = &running.router;
    added(router, "Greet the user", "trial").await;
    let (status, body) = says(router, 2, "owner", 0, "  ").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"], json!("A message of the item's talk says nothing."));
    let (status, body) = says(router, 2, "owner", 2, "Hello.").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body["error"],
        json!("The message says the talk was read up to message 2, and the talk holds 0.")
    );
    let (status, body) = says(router, 9, "owner", 0, "Hello.").await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::NOT_FOUND, &json!("There is no item #9."))
    );
    let (status, _) = post_text(router, "/api/v1/items/2/talk", "not json").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post(
        router,
        "/api/v1/items/2/talk",
        &json!({ "to": "architect", "after": 0, "text": "Hello.", "more": 1 }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post(
        router,
        "/api/v1/items/2/talk",
        &json!({ "from": "owner", "to": "architect", "after": 0, "text": "Hello." }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, words) = refused(router, "/api/v1/items/9/talk").await;
    assert_eq!(
        (status, words.as_str()),
        (StatusCode::NOT_FOUND, "There is no item #9.")
    );
    let (status, _) = refused(router, "/api/v1/items/abc/talk").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(get_json(router, "/api/v1/talks").await, json!({ "talks": [] }));
    assert_eq!(get_json(router, "/api/v1/items/2/talk").await["messages"], json!([]));
}

// Reference: #556 as the owner settled it: the page learns of a new message as it learns of other changes, so that its
// counts move without a reload. A message is an entry of the item's work, so saying it sends the notice of a change of
// that work, and of no other. Fails where a message sends no notice, or one that does not name the item's work.
#[tokio::test(start_paused = true)]
async fn a_message_sends_the_notice_of_a_change_of_its_items_work() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (running, _, handle) = running_kept(
        Box::new(store),
        dir,
        Scripted::new(trial_script()).carriers(&crate::routes::projects()),
        &trial_flow(),
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    added(router, "Greet the user", "trial").await;
    pass(2000).await;
    added(router, "Say goodbye", "trial").await;
    pass(2000).await;
    let mut changes = handle.changes();
    while changes.try_recv().is_ok() {}
    assert_eq!(says(router, 2, "architect", 0, "A question.").await.0, StatusCode::OK);
    pass(1000).await;
    let mut named = Vec::new();
    loop {
        match changes.try_recv() {
            Ok(changed) => named.extend(changed.works.iter().map(|work| work.0)),
            Err(TryRecvError::Empty) => break,
            Err(e) => panic!("the changes cannot be read: {e:?}"),
        }
    }
    assert_eq!(named, [2], "the notices name other than the item's work");
}

// Reference: #556 as the owner settled it: a new message of the architect, an answer or a question alike, is one area
// of what is new in an item the owner follows, counted where the page counts the card's blue count, and not among what
// waits on the owner; the owner's clear up to what was seen clears it; and the items page gives the item again, on the
// cursor the page keeps, as the message is said and as it is cleared. Fails where the message is not an area, is
// counted as a wait, stays new after the clear, or leaves the item off the page's next read.
#[tokio::test(start_paused = true)]
async fn the_architects_message_is_unread_in_a_followed_item_and_the_owners_mark_reads_it() {
    let running = running();
    let router = &running.router;
    let item = added(router, "Greet the user", "trial").await;
    pass(1000).await;
    assert_eq!(
        says(router, item, "owner", 0, "Why is it paused?").await.0,
        StatusCode::OK
    );
    pass(1000).await;
    // The items give the work once they have looked at it.
    let mut first = Value::Null;
    for _ in 0..100 {
        first = get_json(router, "/api/v1/items").await;
        if first["items"][1]["work"]["followed"].is_boolean() {
            break;
        }
        pass(250).await;
    }
    let work = &first["items"][1]["work"];
    assert_eq!(
        work["followed"],
        json!(true),
        "the owner's word did not follow the item"
    );
    assert_eq!(
        work["unreadMessages"],
        json!([]),
        "the owner's own word is unread: {work}"
    );
    assert_eq!(work["talked"], json!(1), "{work}");
    let waits = work["waits"].clone();
    let cursor = first["cursor"].as_str().unwrap().to_string();
    assert_eq!(
        says(router, item, "architect", 1, "It waits for item 4.").await.0,
        StatusCode::OK
    );
    pass(1000).await;
    let since = get_json(router, &format!("/api/v1/items?since={cursor}")).await;
    let given: Vec<u64> = (since["items"].as_array().unwrap().iter())
        .map(|i| i["number"].as_u64().unwrap())
        .collect();
    assert_eq!(given, [item], "the page's next read leaves the item out: {since}");
    let work = &since["items"][0]["work"];
    assert_eq!(work["unreadMessages"], json!([{ "kind": "talk", "n": 2 }]), "{work}");
    // The summary says the number of the talk's latest message, by which the page knows to read the talk again.
    assert_eq!(work["talked"], json!(2), "{work}");
    assert_eq!(
        work["news"],
        json!([]),
        "the architect's words are no section of the card: {work}"
    );
    assert_eq!(work["waits"], waits, "the architect's words wait on the owner: {work}");
    let cursor = since["cursor"].as_str().unwrap().to_string();
    let clear = json!({ "kind": "mark", "of": { "kind": "talk", "n": 2 }, "read": true });
    let (status, body) = post(router, &format!("/api/v1/works/{item}/acts"), &clear).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    pass(1000).await;
    let since = get_json(router, &format!("/api/v1/items?since={cursor}")).await;
    assert_eq!(since["items"][0]["number"], json!(item), "{since}");
    assert_eq!(since["items"][0]["work"]["unreadMessages"], json!([]), "{since}");
}

// What the owner said before the engine was started again is given as the talks are opened again on the same file: a
// read of what waits, made over the new talks with no message said through them, gives it. Fails where what waits is
// worked out of anything but the file, such as what was said through one Talks alone.
#[tokio::test(start_paused = true)]
async fn what_the_owner_said_before_the_engine_started_again_is_given_by_talks_opened_on_the_same_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("store.sqlite");
    let store = Store::open(&file).unwrap();
    let (running, cache, handle) = running_kept(
        Box::new(store),
        dir,
        Scripted::new(trial_script()).carriers(&crate::routes::projects()),
        &trial_flow(),
        levels(),
        web::items_cache::BOUND_MS,
    );
    added(&running.router, "Greet the user", "trial").await;
    pass(1000).await;
    assert_eq!(
        says(&running.router, 2, "owner", 0, "Said before.").await.0,
        StatusCode::OK
    );
    let restarted = (
        web::talks::Talks::open(&file).expect("the talks open"),
        web::overseer_messages::OverseerMessages::none(),
    );
    let flows = web::Flows::dirs(trial_dir().join("flow"), Box::new(trial_has));
    let again = web::with_works_over(flows, cache, handle, levels(), projects(), times(), restarted);
    let answer = get_json(&again, "/api/v1/attention").await;
    let talk: Vec<&Value> = (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["kind"] == json!("talk"))
        .collect();
    assert_eq!(
        talk,
        [&json!({
            "kind": "talk",
            "of": { "work": 2, "item": 2, "title": "Greet the user" },
            "since": START + 1000,
            "messages": 1,
        })],
        "{answer}"
    );
}

// The item window pages by work place. The first page must say who can
// receive now, including on a paused item where no line has joined yet.
#[tokio::test(start_paused = true)]
async fn the_conversation_has_one_cursor_for_the_item_and_keeps_the_session_beside_its_role() {
    let running = running();
    let router = &running.router;
    let item = added(router, "A check", "trial").await;
    let path = format!("/api/v1/items/{item}/conversation");
    // The trial flow's lines take no messages of the owner's, so only the architect is offered.
    assert_eq!(
        get_json(router, &path).await["recipients"],
        json!([{ "role": "architect", "refused": null }])
    );
    for (from, after, text) in [
        ("owner", 0, "First?"),
        ("owner", 0, "Second?"),
        ("architect", 1, "Only the first."),
    ] {
        assert_eq!(says(router, item, from, after, text).await.0, StatusCode::OK);
    }
    let page = get_json(router, &format!("{path}?count=1")).await;
    assert_eq!(page["answered"]["byRole"]["architect"], 1);
    assert_eq!(page["earlier"], 2);
    let last = &page["messages"][0];
    assert_eq!(last["from"], "architect");
    assert_eq!(last["to"], "owner");
    assert_eq!(last["actor"], json!({"Session":"architect"}));
    let first = get_json(router, &format!("{path}?before={}", last["place"])).await;
    assert_eq!(first["earlier"], 0);
    let messages = first["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["n"], 1);
    assert_eq!(messages[0]["answered"], true);
    assert_eq!(messages[1]["answered"], false);
}
