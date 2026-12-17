//! The owner's pause with its reason and the items it waits for: as the act takes it and refuses it, and as the work,
//! the candidates and the attention say it.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::routes::{add_item, get_json, pass, post, post_as, running, running_on};

/// An item of the trial flow, added paused, depending on none. Added with [`add_item`], it stands under a home of its own,
/// which has the number before it: the first item is #2, the second #4.
fn item(title: &str) -> Value {
    json!({
        "title": title,
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Please.", "value": null }],
    })
}

/// The items that could be let on, by their numbers.
fn candidates(answer: &Value) -> Vec<Value> {
    (answer["rows"].as_array().unwrap().iter())
        .map(|row| row["row"]["item"].clone())
        .collect()
}

/// The lines of the attention that say a pause is over, as the item numbers they wait for.
fn over(answer: &Value) -> Vec<(u64, Vec<u64>)> {
    (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["kind"] == "pauseOver")
        .map(|line| {
            let items = line["items"].as_array().unwrap().iter();
            (
                line["of"]["work"].as_u64().unwrap(),
                items.map(|i| i.as_u64().unwrap()).collect(),
            )
        })
        .collect()
}

// A pause the owner makes may say why, and the items it waits for: the work says them, and says which have not merged
// or been cancelled; the candidates leave it out until each has, and count it; the attention gives a line once each has.
#[tokio::test(start_paused = true)]
async fn a_pause_that_waits_for_an_item_says_so_is_no_candidate_until_it_is_cancelled_and_is_a_line_then() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Base")).await;
    add_item(router, &item("After the base")).await;
    let pause = json!({ "kind": "pause", "why": "After the base is in.", "waitsFor": [2, 2] });
    assert_eq!(
        post(router, "/api/v1/works/4/acts", &pause).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let now = get_json(router, "/api/v1/works/4").await["summary"]["now"].clone();
    assert_eq!(
        (&now["kind"], &now["by"], &now["why"], &now["waitsFor"], &now["open"]),
        (
            &json!("paused"),
            &json!("owner"),
            &json!("After the base is in."),
            &json!([2]),
            &json!([2])
        )
    );
    // It is no candidate while the base has not ended, and the count says so.
    let before = get_json(router, "/api/v1/plan/candidates").await;
    assert_eq!(
        (candidates(&before), &before["total"], &before["waiting"]),
        (vec![json!(2)], &json!(1), &json!(1))
    );
    assert_eq!(over(&get_json(router, "/api/v1/attention").await), vec![]);
    // Once the base is cancelled, the work's pause says what it waited for is over, it is a candidate, and a line. The root
    // of the project, which was the home of the base, still waits for the home of the work after it.
    let cancel = json!({ "why": "Not needed", "changes": [{ "kind": "cancel", "item": 2 }] });
    assert_eq!(post(router, "/api/v1/items/changes", &cancel).await.0, StatusCode::OK);
    let now = get_json(router, "/api/v1/works/4").await["summary"]["now"].clone();
    assert_eq!((&now["waitsFor"], now.get("open")), (&json!([2]), None));
    let after = get_json(router, "/api/v1/plan/candidates").await;
    assert_eq!((candidates(&after), &after["waiting"]), (vec![json!(4)], &json!(0)));
    let line = get_json(router, "/api/v1/attention").await;
    assert_eq!(over(&line), vec![(4, vec![2])]);
    // The line carries the pause, with the reason it was made for, so that whoever lets the work on reads it first.
    let pause = (line["lines"].as_array().unwrap().iter())
        .find(|line| line["kind"] == "pauseOver")
        .map(|line| line["now"].clone())
        .expect("the line of the pause that is over");
    assert_eq!(
        (&pause["kind"], &pause["by"], &pause["why"]),
        (&json!("paused"), &json!("owner"), &json!("After the base is in."))
    );
    // A pause with no reason and no item is as it was: it says neither.
    let plain = json!({ "kind": "pause" });
    assert_eq!(
        post(router, "/api/v1/works/4/acts", &plain).await.0,
        StatusCode::NO_CONTENT
    );
    let now = get_json(router, "/api/v1/works/4").await["summary"]["now"].clone();
    assert_eq!((now.get("waitsFor"), &now["why"]), (None, &Value::Null));
}

// An item the pause waits for is one there is, and not the item of the work's own, which it would wait for for ever; the
// refusal changes nothing.
#[tokio::test(start_paused = true)]
async fn a_pause_cannot_wait_for_an_item_there_is_none_of_or_for_its_own_work_and_changes_nothing() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Base")).await;
    let unprocessable = StatusCode::UNPROCESSABLE_ENTITY;
    let nowhere = json!({ "kind": "pause", "waitsFor": [9] });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &nowhere).await,
        (unprocessable, json!({ "error": "There is no item #9." }))
    );
    let itself = json!({ "kind": "pause", "waitsFor": [2] });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &itself).await,
        (
            unprocessable,
            json!({ "error": "A pause cannot wait for item #2 of its own work, which would wait for ever." })
        )
    );
    let now = get_json(router, "/api/v1/works/2").await["summary"]["now"].clone();
    assert_eq!(now.get("waitsFor"), None);
}

// An item may be added paused with its reason and the items its pause waits for, which the work says as it does of a
// pause made later; one added paused for an item there is none of is refused.
#[tokio::test(start_paused = true)]
async fn an_item_is_added_paused_with_its_reason_and_the_items_its_pause_waits_for() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Base")).await;
    let mut after = item("After the base");
    after["why"] = json!("After the base is in.");
    after["waitsFor"] = json!([2]);
    assert_eq!(
        add_item(router, &after).await,
        (StatusCode::OK, json!({ "item": 4, "work": 4 }))
    );
    let now = get_json(router, "/api/v1/works/4").await["summary"]["now"].clone();
    assert_eq!(
        (&now["why"], &now["waitsFor"], &now["open"]),
        (&json!("After the base is in."), &json!([2]), &json!([2]))
    );
    after["waitsFor"] = json!([9]);
    assert_eq!(
        add_item(router, &after).await,
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({ "error": "There is no item #9." })
        )
    );
}

// A pause that waits on the owner says in its reason what the owner is to decide: the work's waits on the owner hold one
// that says who paused it and what to decide, and the owner's letting on takes it away. One with no reason is refused
// and keeps nothing, as the page has no way to say what the owner is to decide.
#[tokio::test(start_paused = true)]
async fn a_pause_that_waits_on_the_owner_is_one_of_the_works_waits_until_the_owner_lets_the_work_on() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Greet")).await;
    let waits = |page: &Value| page["summary"]["waits"].clone();
    // The work was added paused with no reason: it waits on the owner for nothing.
    assert_eq!(waits(&get_json(router, "/api/v1/works/2").await), json!([]));
    let no_reason = json!({ "kind": "pause", "waitsOnOwner": true });
    let (status, _) = post(router, "/api/v1/works/2/acts", &no_reason).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        waits(&get_json(router, "/api/v1/works/2").await),
        json!([]),
        "a refused pause keeps nothing"
    );
    let pause = json!({ "kind": "pause", "why": "Release it after the review?", "waitsOnOwner": true });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &pause).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let record = get_json(router, "/api/v1/works/2/record").await;
    let pause_at = record["steps"].as_array().unwrap().last().unwrap()["at"].clone();
    assert_eq!(
        waits(&get_json(router, "/api/v1/works/2").await),
        json!([{
            "key": "owner-decides",
            "why": "You paused the work until you decide. Release it after the review?",
            "ends": { "kind": "ownerPause", "pause": pause_at },
        }])
    );
    assert_eq!(
        post(
            router,
            "/api/v1/works/2/acts",
            &json!({ "kind": "resume", "ownerWait": pause_at }),
        )
        .await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    assert_eq!(waits(&get_json(router, "/api/v1/works/2").await), json!([]));
    let record = get_json(router, "/api/v1/works/2/record").await;
    let resumed: Vec<&Value> = (record["steps"].as_array().unwrap().iter())
        .filter(|step| step["kind"] == "resumed")
        .collect();
    assert_eq!(resumed.len(), 1, "{record}");
    assert!(resumed[0]["at"].as_u64() > pause_at.as_u64(), "{record}");
}

#[tokio::test(start_paused = true)]
async fn a_wait_to_resume_a_delivery_says_it_can_deliver() {
    let running = running();
    let router = &running.router;
    let delivery = json!({
        "title": "Deliver the reviewed work",
        "dependsOn": [],
        "project": "trial",
        "flow": "deliver",
        "writes": [],
        "why": "Decide whether the delivery is ready.",
        "waitsOnOwner": true,
    });
    let (status, added) = add_item(router, &delivery).await;
    assert_eq!(status, StatusCode::OK, "{added}");
    let work = added["work"].as_u64().expect("the delivery has a work");
    let shown = get_json(router, &format!("/api/v1/works/{work}")).await;
    let ends = &shown["summary"]["waits"][0]["ends"];
    assert_eq!(ends["kind"], "ownerPause");
    assert_eq!(ends["canDeliver"], true);
}

#[tokio::test(start_paused = true)]
async fn the_overseer_withdraws_the_owner_wait_without_resuming_the_work() {
    let running = running_on(
        Box::new(store::Store::in_memory().unwrap()),
        tempfile::tempdir().unwrap(),
    );
    let router = &running.router;
    add_item(router, &item("Decide which part to build")).await;
    let acts = "/api/v1/works/2/acts";
    let page = "/api/v1/works/2";
    let record = "/api/v1/works/2/record";
    let attention = |answer: &Value| {
        answer["lines"].as_array().unwrap().iter().any(|line| {
            line["kind"] == "forAPerson"
                && line["of"]["work"] == 2
                && line["waits"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|wait| wait["key"] == "owner-decides")
        })
    };

    let asking = json!({ "kind": "pause", "why": "Which part should we build?", "waitsOnOwner": true });
    assert_eq!(post(router, acts, &asking).await.0, StatusCode::NO_CONTENT);
    let seen = get_json(router, "/api/v1/attention").await;
    assert!(attention(&seen));
    let since = format!("/api/v1/attention?since={}", seen["mark"].as_str().unwrap());
    let before = get_json(router, record).await;
    let pause = before["steps"].as_array().unwrap().last().unwrap()["at"]
        .as_u64()
        .unwrap();
    let plain = json!({ "kind": "pause", "why": "Keep it paused until the follow-up work is added." });
    assert_eq!(post(router, acts, &plain).await.0, StatusCode::NO_CONTENT);
    let overlaid = get_json(router, page).await;
    assert_eq!(overlaid["summary"]["waits"][0]["key"], "owner-decides");
    assert_eq!(overlaid["summary"]["waits"][0]["ends"]["overlaidWhy"], plain["why"]);
    assert_eq!(overlaid["summary"]["now"]["why"], plain["why"]);
    assert!(attention(&get_json(router, "/api/v1/attention").await));
    let unchanged = get_json(router, &since).await;
    assert!(
        !attention(&unchanged),
        "the same marked wait was reported again: {unchanged}"
    );

    let withdraw = json!({ "kind": "withdrawOwnerWait", "pause": pause });
    let (status, _) = post_as(router, acts, &withdraw, Some("session:other")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        get_json(router, page).await["summary"]["waits"],
        overlaid["summary"]["waits"]
    );
    let (status, body) = post_as(router, acts, &withdraw, Some("session:overseer")).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

    let after = get_json(router, page).await;
    assert_eq!(after["summary"]["waits"], json!([]));
    assert_eq!(after["summary"]["paused"], overlaid["summary"]["paused"]);
    assert_eq!(after["summary"]["now"], overlaid["summary"]["now"]);
    assert_eq!(after["summary"]["from"], Value::Null);
    assert!(!attention(&get_json(router, "/api/v1/attention").await));
    let history = get_json(router, record).await;
    let steps = history["steps"].as_array().unwrap();
    assert!(steps.iter().all(|step| step["kind"] != "resumed"));
    let withdrew = steps.last().unwrap();
    assert_eq!(withdrew["kind"], "ownerWaitWithdrawn");
    assert_eq!(withdrew["pause"], pause);
    assert_eq!(withdrew["actor"], json!({ "Session": "overseer" }));
    let (status, _) = post_as(router, acts, &json!({ "kind": "resume" }), Some("session:other")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(post(router, acts, &withdraw).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(get_json(router, record).await, history);
    assert!(
        history["steps"]
            .as_array()
            .unwrap()
            .contains(before["steps"].as_array().unwrap().last().unwrap())
    );
    let (status, body) = post_as(router, acts, &json!({ "kind": "resume" }), Some("session:overseer")).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(get_json(router, page).await["summary"]["paused"], Value::Null);
}

#[tokio::test(start_paused = true)]
async fn the_old_owner_wait_card_cannot_withdraw_or_resume_a_new_wait() {
    let running = running_on(
        Box::new(store::Store::in_memory().unwrap()),
        tempfile::tempdir().unwrap(),
    );
    let router = &running.router;
    add_item(router, &item("Choose the first part")).await;
    let acts = "/api/v1/works/2/acts";
    let page = "/api/v1/works/2";
    let mark = |why: &str| json!({ "kind": "pause", "why": why, "waitsOnOwner": true });
    assert_eq!(
        post(router, acts, &mark("Choose the first part.")).await.0,
        StatusCode::NO_CONTENT
    );
    let old = get_json(router, page).await["summary"]["waits"][0]["ends"]["pause"].clone();
    assert!(old.is_u64());
    let seen = get_json(router, "/api/v1/attention").await;
    assert_eq!(
        post_as(
            router,
            acts,
            &mark("Choose the revised first part."),
            Some("session:planner")
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    let newer = get_json(router, page).await["summary"].clone();
    assert_ne!(old, newer["waits"][0]["ends"]["pause"]);
    let since = format!("/api/v1/attention?since={}", seen["mark"].as_str().unwrap());
    let changed = get_json(router, &since).await;
    assert!(
        changed["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| { line["of"]["work"] == 2 && line["waits"] == newer["waits"] }),
        "the replacement mark was not reported: {changed}"
    );
    for act in [
        json!({ "kind": "resume", "ownerWait": old }),
        json!({ "kind": "withdrawOwnerWait", "pause": old }),
        json!({ "kind": "deferOwnerWait", "pause": old }),
        json!({ "kind": "cancelOwnerWait", "pause": old }),
    ] {
        assert_eq!(post(router, acts, &act).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(get_json(router, page).await["summary"], newer);
    }

    let current = newer["waits"][0]["ends"]["pause"].clone();
    assert_eq!(
        post(router, acts, &json!({ "kind": "withdrawOwnerWait", "pause": current }))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let held = get_json(router, page).await;
    assert_eq!(held["summary"]["waits"], json!([]));
    assert_eq!(held["summary"]["paused"], newer["paused"]);
    assert_eq!(
        post(router, acts, &mark("Check the final choice.")).await.0,
        StatusCode::NO_CONTENT
    );
    let current = get_json(router, page).await["summary"]["waits"][0]["ends"]["pause"].clone();
    assert_eq!(
        post(router, acts, &json!({ "kind": "resume", "ownerWait": current }))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let resumed = get_json(router, page).await;
    assert_eq!(resumed["summary"]["waits"], json!([]));
    assert_eq!(resumed["summary"]["paused"], Value::Null);
}

#[tokio::test(start_paused = true)]
async fn a_current_owner_wait_can_defer_or_cancel_without_beginning_work() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Choose whether to start")).await;
    let acts = "/api/v1/works/2/acts";
    let page = "/api/v1/works/2";
    let mark = json!({ "kind": "pause", "why": "Choose whether to start.", "waitsOnOwner": true });
    assert_eq!(post(router, acts, &mark).await.0, StatusCode::NO_CONTENT);
    let before = get_json(router, page).await;
    let pause = &before["summary"]["waits"][0]["ends"]["pause"];
    let defer = json!({ "kind": "deferOwnerWait", "pause": pause });
    assert!(
        !post_as(router, acts, &defer, Some("session:planner"))
            .await
            .0
            .is_success()
    );
    assert_eq!(post(router, acts, &defer).await.0, StatusCode::NO_CONTENT);
    let deferred = get_json(router, page).await;
    assert_eq!(deferred["summary"]["now"], before["summary"]["now"]);
    assert_eq!(deferred["summary"]["waits"], json!([]));
    // Deferral keeps the pause, so the owner still decides whether the item starts and finds it among what the owner
    // could let on; the architect's list of what could start leaves it out (`routes::look_lists`).
    assert_eq!(deferred["summary"]["paused"], before["summary"]["paused"]);
    let candidates_after = get_json(router, "/api/v1/plan/candidates").await;
    assert!(candidates(&candidates_after).contains(&json!(2)), "{candidates_after}");
    assert!(
        !post_as(router, acts, &json!({ "kind": "resume" }), Some("session:planner"))
            .await
            .0
            .is_success()
    );

    assert_eq!(post(router, acts, &mark).await.0, StatusCode::NO_CONTENT);
    let again = get_json(router, page).await;
    let pause = &again["summary"]["waits"][0]["ends"]["pause"];
    let cancel = json!({ "kind": "cancelOwnerWait", "pause": pause });
    assert!(
        !post_as(router, acts, &cancel, Some("session:planner"))
            .await
            .0
            .is_success()
    );
    assert_eq!(post(router, acts, &cancel).await.0, StatusCode::NO_CONTENT);
    let ended = get_json(router, page).await;
    assert_eq!(ended["summary"]["now"]["kind"], "cancelled");
    assert_eq!(ended["summary"]["waits"], json!([]));
    let record = get_json(router, "/api/v1/works/2/record").await;
    assert!(
        (record["steps"].as_array().unwrap().iter()).all(|entry| entry["kind"] != "resumed"),
        "{record}"
    );
    assert!(
        ended["summary"]["cells"]
            .as_array()
            .unwrap()
            .iter()
            .all(|cell| cell["finished"] == 0)
    );
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_owner_wait_stays_closed_when_the_item_reopens() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Choose whether to start")).await;
    let acts = "/api/v1/works/2/acts";
    let page = "/api/v1/works/2";
    let mark = json!({ "kind": "pause", "why": "Choose whether to start.", "waitsOnOwner": true });
    assert_eq!(post(router, acts, &mark).await.0, StatusCode::NO_CONTENT);
    let marked = get_json(router, page).await;
    let pause = &marked["summary"]["waits"][0]["ends"]["pause"];
    assert!(pause.is_u64());
    let cancel = json!({ "kind": "cancelOwnerWait", "pause": pause });
    assert_eq!(post(router, acts, &cancel).await.0, StatusCode::NO_CONTENT);
    let reopen = json!({ "why": "Needed after all", "changes": [{ "kind": "reopen", "item": 2 }] });
    assert_eq!(post(router, "/api/v1/items/changes", &reopen).await.0, StatusCode::OK);
    let record = "/api/v1/works/2/record";
    let reopened = get_json(router, record).await;
    for old in [
        cancel,
        json!({ "kind": "deferOwnerWait", "pause": pause }),
        json!({ "kind": "resume", "ownerWait": pause }),
    ] {
        assert_eq!(post(router, acts, &old).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let summary = &get_json(router, page).await["summary"];
    assert_eq!(summary["waits"], json!([]));
    assert_eq!(summary["paused"], marked["summary"]["paused"]);
    assert_eq!(get_json(router, record).await, reopened);
    assert_eq!(
        post_as(router, acts, &json!({ "kind": "resume" }), Some("session:planner"))
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test(start_paused = true)]
async fn a_pause_reference_belongs_to_its_item_even_when_two_marks_share_a_place() {
    let running = running_on(
        Box::new(store::Store::in_memory().unwrap()),
        tempfile::tempdir().unwrap(),
    );
    let router = &running.router;
    add_item(router, &item("Choose the wording")).await;
    add_item(router, &item("Choose the title")).await;
    let mark = json!({ "kind": "pause", "why": "Choose the draft.", "waitsOnOwner": true });
    let maker = Some("session:planner");
    let mut places = Vec::new();
    for work in ["/api/v1/works/2", "/api/v1/works/4"] {
        assert_eq!(
            post_as(router, &format!("{work}/acts"), &mark, maker).await.0,
            StatusCode::NO_CONTENT
        );
        let record = get_json(router, &format!("{work}/record")).await;
        let pause = record["steps"].as_array().unwrap().last().unwrap();
        assert_eq!(pause["kind"], "paused");
        places.push(pause["at"].as_u64().expect("the pause has a recorded place"));
    }
    let pause = places[0];
    assert_eq!(pause, places[1]);
    let first = get_json(router, "/api/v1/works/2").await;
    let second = get_json(router, "/api/v1/works/4").await;

    let withdrawal = json!({ "kind": "withdrawOwnerWait", "pause": pause, "item": 2 });
    let (status, body) = post_as(router, "/api/v1/works/2/acts", &withdrawal, maker).await;
    assert_eq!(
        status,
        StatusCode::NO_CONTENT,
        "the maker can withdraw its own mark: {body}"
    );
    let (status, body) = post_as(router, "/api/v1/works/4/acts", &withdrawal, maker).await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "cross-item withdrawal: {body}"
    );
    assert_eq!(
        body["error"],
        "The owner wait reference is for item #2. This work is for item #4."
    );
    assert_eq!(get_json(router, "/api/v1/works/4").await["summary"], second["summary"]);

    let old_card = json!({ "kind": "resume", "ownerWait": pause });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &old_card).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let withdrawn = get_json(router, "/api/v1/works/2").await;
    assert_eq!(withdrawn["summary"]["waits"], json!([]));
    assert_eq!(withdrawn["summary"]["paused"], first["summary"]["paused"]);
    assert_eq!(withdrawn["summary"]["now"], first["summary"]["now"]);
}

// A pause waits for an item until that item has merged or been cancelled. An item cancelled and then reopened has not
// been cancelled, so the pause waits for it again: the work says it is open, and it is no candidate.
#[tokio::test(start_paused = true)]
async fn a_pause_waits_again_for_an_item_that_was_cancelled_and_reopened() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Base")).await;
    add_item(router, &item("After the base")).await;
    let pause = json!({ "kind": "pause", "why": "After the base is in.", "waitsFor": [2] });
    post(router, "/api/v1/works/4/acts", &pause).await;
    let cancel = json!({ "why": "Not needed", "changes": [{ "kind": "cancel", "item": 2 }] });
    assert_eq!(post(router, "/api/v1/items/changes", &cancel).await.0, StatusCode::OK);
    let now = get_json(router, "/api/v1/works/4").await["summary"]["now"].clone();
    assert_eq!(now.get("open"), None, "{now}");
    let reopen = json!({ "why": "Needed after all", "changes": [{ "kind": "reopen", "item": 2 }] });
    assert_eq!(post(router, "/api/v1/items/changes", &reopen).await.0, StatusCode::OK);
    let now = get_json(router, "/api/v1/works/4").await["summary"]["now"].clone();
    assert_eq!((&now["waitsFor"], &now["open"]), (&json!([2]), &json!([2])), "{now}");
    let after = get_json(router, "/api/v1/plan/candidates").await;
    assert!(!candidates(&after).contains(&json!(4)), "{after}");
    assert_eq!(after["waiting"], json!(1));
}

// A pause the owner lifts waits for nothing any more, so the attention gives no line of the pause being over when the
// items it waited for end after the lift. The driver's test lifts a pause only after they ended; the order here is the
// other, at the route.
#[tokio::test(start_paused = true)]
async fn a_pause_that_is_lifted_says_no_items_and_is_no_line_when_they_end_after() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Base")).await;
    add_item(router, &item("After the base")).await;
    let pause = json!({ "kind": "pause", "why": "After the base is in.", "waitsFor": [2] });
    post(router, "/api/v1/works/4/acts", &pause).await;
    assert_eq!(
        post(router, "/api/v1/works/4/acts", &json!({ "kind": "resume" }))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let cancel = json!({ "why": "Not needed", "changes": [{ "kind": "cancel", "item": 2 }] });
    post(router, "/api/v1/items/changes", &cancel).await;
    assert_eq!(over(&get_json(router, "/api/v1/attention").await), vec![]);
}

// An item is added with its work paused and no round of it begun: the pause says so, as the first of its rounds, which the
// summary gives, is none. Once a round has begun and the work is paused, the pause says a round has.
#[tokio::test(start_paused = true)]
async fn a_pause_says_whether_a_round_of_the_work_has_begun() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Greet")).await;
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(
        (&page["summary"]["now"]["kind"], &page["summary"]["now"]["ran"]),
        (&json!("paused"), &json!(false))
    );
    assert_eq!(page["summary"]["from"], Value::Null);
    // Let on, its first round runs for a second and a half; the owner pauses it while it does.
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &json!({ "kind": "resume" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    pass(500).await;
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &json!({ "kind": "pause" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    pass(3000).await;
    let page = get_json(router, "/api/v1/works/2").await;
    let now = &page["summary"]["now"];
    assert_eq!(
        (&now["kind"], &now["by"], &now["ran"]),
        (&json!("paused"), &json!("owner"), &json!(true))
    );
    assert!(
        page["summary"]["from"].is_u64(),
        "a round has begun: {}",
        page["summary"]["from"]
    );
}

// A round the engine would send back, which the owner's pause holds back, is a cell whose round is given again, as one
// whose round failed is; a cell whose round is under way is running, and that does not change with the pause.
#[tokio::test(start_paused = true)]
async fn a_return_the_engine_sends_back_that_a_pause_holds_is_a_cell_to_be_given_again() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Greet")).await;
    post(router, "/api/v1/works/2/acts", &json!({ "kind": "resume" })).await;
    pass(500).await;
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(page["summary"]["cells"][0]["state"], "running");
    post(router, "/api/v1/works/2/acts", &json!({ "kind": "pause" })).await;
    // The plan's first round deals with nothing, which the engine sends back; the pause holds the round it is given again.
    pass(3000).await;
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(page["summary"]["now"]["kind"], "paused");
    assert_eq!(
        page["summary"]["cells"][0],
        json!({ "cell": "plan", "state": "failed", "finished": 0, "record": null, "open": 1 })
    );
    // Let on, it is given the round again: it runs.
    post(router, "/api/v1/works/2/acts", &json!({ "kind": "resume" })).await;
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(page["summary"]["cells"][0]["state"], "running");
}
