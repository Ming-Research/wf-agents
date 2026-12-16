//! The owner's pause with its reason and the items it waits for: as the act takes it and refuses it, and as the work,
//! the candidates and the attention say it.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::routes::{add_item, get_json, pass, post, running};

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
    assert_eq!(
        waits(&get_json(router, "/api/v1/works/2").await),
        json!([{
            "key": "owner-decides",
            "why": "You paused the work until you decide. Release it after the review?",
            "ends": { "kind": "resume" },
        }])
    );
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &json!({ "kind": "resume" })).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    assert_eq!(waits(&get_json(router, "/api/v1/works/2").await), json!([]));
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
