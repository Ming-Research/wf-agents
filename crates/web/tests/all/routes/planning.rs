//! The reads of the plan, under `/api/v1/plan/`: what changed since a mark, where a text is mentioned, what an item
//! waits for and what waits for it, the items an item depends on in their order, and the tags; and the order of such
//! a layer put in whole, under `/api/v1/items/order-layer`.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::routes::look::{add, home, opened};
use crate::routes::merging_outside::{ended_as_merged, running_asking};
use crate::routes::{add_item, ask, get_json, pass, post, post_as, rooted, running};

/// An item of the trial flow, depending on these, carrying these tags, its request saying this. Added with
/// [`add_item`], it stands under a home, which has the number before it: the first item is #2 under the root of the
/// project, #1, the second #4 under a home of its own. A test whose items depend on the first calls [`rooted`] first, and
/// its first item is #3 under a home of its own, #2.
fn item(title: &str, on: Value, tags: Value, request: &str) -> Value {
    json!({
        "title": title,
        "dependsOn": on,
        "tags": tags,
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": request, "value": null }],
    })
}

#[tokio::test(start_paused = true)]
async fn the_changes_are_bounded_and_what_is_left_out_of_them_comes_again() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Item", json!([]), json!([]), "Please.")).await;
    let tags: Vec<Value> = (0..69)
        .map(|n| json!({ "kind": "tag", "item": 2, "tag": format!("t{n}") }))
        .collect();
    let (status, _) = post(
        router,
        "/api/v1/items/changes",
        &json!({ "why": "Tagged", "changes": tags }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    // 2 added, the root and the item, the change that makes the root depend on the item, and 69 tags in one batch, each
    // a change: 72, of which 30 are given, and the 42 left out given from the mark, 30 of them and then the last 12.
    let first = get_json(router, "/api/v1/plan/changes").await;
    assert_eq!(first["lines"].as_array().unwrap().len(), 30);
    assert_eq!(first["leftOut"], 42);
    let mark = first["mark"].as_str().unwrap().to_string();
    let rest = get_json(router, &format!("/api/v1/plan/changes?since={mark}")).await;
    assert_eq!(rest["lines"].as_array().unwrap().len(), 30);
    assert_eq!(rest["leftOut"], 12);
    let mark = rest["mark"].as_str().unwrap().to_string();
    let last = get_json(router, &format!("/api/v1/plan/changes?since={mark}")).await;
    assert_eq!(last["lines"].as_array().unwrap().len(), 12);
    assert_eq!(last["leftOut"], 0);
    let mark = last["mark"].as_str().unwrap().to_string();
    let none = get_json(router, &format!("/api/v1/plan/changes?since={mark}")).await;
    assert_eq!(none["lines"], json!([]));
}

#[tokio::test(start_paused = true)]
async fn a_walk_goes_up_to_what_an_item_depends_on_and_down_to_what_depends_on_it_to_a_depth() {
    let running = running();
    let router = &running.router;
    // The root of the project is #1, A is #3, B #5, C #7 and D #9, each under the home before it.
    rooted(router, "trial").await;
    for (title, on) in [
        ("A", json!([])),
        ("B", json!([3])),
        ("C", json!([5])),
        ("D", json!([7])),
    ] {
        add_item(router, &item(title, on, json!([]), "Please.")).await;
    }
    let graph = get_json(router, "/api/v1/plan/graph/5").await;
    assert_eq!(graph["item"]["item"], 5);
    assert_eq!(graph["up"][0]["row"]["item"], 3);
    // Each step says whether its dependency is the main one of the item depended on: the first on each one is, and
    // the home of an item depends on it before any other does. B's home is B's first dependent, and C comes second.
    assert_eq!(graph["up"][0]["main"], json!(false));
    assert_eq!(graph["down"][0]["row"]["item"], 4);
    assert_eq!(graph["down"][0]["main"], json!(true));
    assert_eq!(graph["down"][1]["row"]["item"], 7);
    assert_eq!(graph["down"][1]["main"], json!(false));
    assert_eq!(graph["down"][1]["next"][0]["row"]["item"], 6);
    assert_eq!(graph["down"][1]["next"][1]["row"]["item"], 9);
    // One step down: what is past it is counted, not shown: B's home's root, C's home, D, D's home and the root.
    let graph = get_json(router, "/api/v1/plan/graph/5?way=down&depth=1").await;
    assert_eq!(graph["up"], json!([]));
    assert_eq!(graph["down"][1]["next"], json!([]));
    assert_eq!(graph["down"][1]["beyond"], 4);
    assert_eq!(graph["leftOut"], 5);
    let (status, _, body) = ask(router, Method::GET, "/api/v1/plan/graph/99").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body, json!({ "error": "There is no item #99." }));
    assert_eq!(
        ask(router, Method::GET, "/api/v1/plan/graph/5?way=sideways").await.0,
        StatusCode::BAD_REQUEST
    );
}

/// The items of a layer as the answer gives them: each item with its place.
fn placed(layer: &Value) -> Vec<(u64, Option<u64>)> {
    (layer["items"].as_array().expect("the items are given").iter())
        .map(|item| (item["item"].as_u64().unwrap(), item["place"].as_u64()))
        .collect()
}

// The layer of an item is read in its order, each item with its place, and put in an order by one request that names
// each of its items once: it is made as the fewest moves, the layer read after it follows, an order that leaves one out
// is refused naming it with nothing changed, and an order the layer stands in already changes nothing. Fails where the
// order read is not the order made, the refusal names no item or lets a move be made, or an order that stands is made
// again. An item that ended as merged outside stands after those that have not, with no place and the standing
// `merged`; the order of the others is made without naming it, and one that names it is refused naming it. Fails where
// the ended item has a place or another standing, comes before an item that has not ended, or must be named.
#[tokio::test(start_paused = true)]
async fn a_layer_is_read_in_its_order_and_put_in_order_whole_by_a_request_naming_each_item() {
    let (running, _) = running_asking(None);
    let router = &running.router;
    // The root of the project is #1, A is #3, B #5, C #7 and D #9, which depends on the three, in that order.
    rooted(router, "trial").await;
    for (title, on) in [
        ("A", json!([])),
        ("B", json!([])),
        ("C", json!([])),
        ("D", json!([3, 5, 7])),
    ] {
        add_item(router, &item(title, on, json!([]), "Please.")).await;
    }
    let layer = get_json(router, "/api/v1/plan/layer/9").await;
    assert_eq!((layer["item"].as_u64(), layer["title"].as_str()), (Some(9), Some("D")));
    assert_eq!((layer["total"].as_u64(), layer["going"].as_u64()), (Some(3), Some(3)));
    assert_eq!(placed(&layer), [(3, Some(1)), (5, Some(2)), (7, Some(3))]);
    assert_eq!(layer["items"][0]["flow"], "trial");
    const ORDER: &str = "/api/v1/items/order-layer";
    let asked = |items: Value| json!({ "why": "C first", "item": 9, "items": items });
    assert_eq!(
        post(router, ORDER, &asked(json!([7, 3, 5]))).await,
        (StatusCode::OK, json!({ "changed": [true] }))
    );
    let layer = get_json(router, "/api/v1/plan/layer/9").await;
    assert_eq!(placed(&layer), [(7, Some(1)), (3, Some(2)), (5, Some(3))]);
    // The same order again changes nothing.
    assert_eq!(
        post(router, ORDER, &asked(json!([7, 3, 5]))).await,
        (StatusCode::OK, json!({ "changed": [] }))
    );
    // An order that leaves B out is refused naming it, and the layer is as it was.
    let (status, body) = post(router, ORDER, &asked(json!([5, 3]))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let words = body["error"].as_str().expect("the refusal says why");
    assert!(words.contains("it leaves out #7"), "{words}");
    let layer = get_json(router, "/api/v1/plan/layer/9").await;
    assert_eq!(placed(&layer), [(7, Some(1)), (3, Some(2)), (5, Some(3))]);
    // A page begins at the place asked.
    let layer = get_json(router, "/api/v1/plan/layer/9?from=3").await;
    assert_eq!((layer["from"].as_u64(), layer["total"].as_u64()), (Some(3), Some(3)));
    assert_eq!(placed(&layer), [(5, Some(3))]);
    // What is not there, or says nothing to put in order, is refused.
    let (status, _, _) = ask(router, Method::GET, "/api/v1/plan/layer/99").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = post(router, ORDER, &asked(json!([]))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = post(router, ORDER, &json!({ "why": " ", "item": 9, "items": [3] })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // A merged one has no place and follows the others, whatever its place in the order was; the order of the others is
    // made without it, and naming it is refused.
    assert_eq!(
        post(router, "/api/v1/items/changes", &ended_as_merged(9, 3)).await,
        (StatusCode::OK, json!({ "changed": [true] }))
    );
    let layer = get_json(router, "/api/v1/plan/layer/9").await;
    assert_eq!((layer["total"].as_u64(), layer["going"].as_u64()), (Some(3), Some(2)));
    assert_eq!(placed(&layer), [(7, Some(1)), (5, Some(2)), (3, None)]);
    assert_eq!(layer["items"][2]["standing"]["kind"], "merged");
    assert_eq!(
        post(router, ORDER, &asked(json!([5, 7]))).await,
        (StatusCode::OK, json!({ "changed": [true] }))
    );
    let layer = get_json(router, "/api/v1/plan/layer/9").await;
    assert_eq!(placed(&layer), [(5, Some(1)), (7, Some(2)), (3, None)]);
    let (status, body) = post(router, ORDER, &asked(json!([5, 7, 3]))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let words = body["error"].as_str().expect("the refusal says why");
    assert!(words.contains("#3"), "{words}");
}

// A page of a layer holds at most the items asked for and says how many there are in all, and the next page begins at the
// place after the last item given; the answers of the plan hold a page of `LAYERED`. Fails where a layer of more items
// than a page holds gives them all, or the next page begins elsewhere.
#[test]
fn a_page_of_a_layer_holds_at_most_the_items_asked_for_and_the_next_begins_after_it() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let parts: Vec<u64> = (0..3)
        .map(|n| {
            add(&mut driver, (&format!("Part {n}"), "trial", "A part."), &[root], &[])
                .0
                .0
        })
        .collect();
    let page = web::plan::Layer::page(&driver, root.0, 1, 2).expect("the layer is there");
    assert_eq!((page.total, page.going, page.from), (3, 3, 1));
    let items: Vec<u64> = page.items.iter().map(|item| item.item).collect();
    assert_eq!(items, parts[..2]);
    let page = web::plan::Layer::page(&driver, root.0, 3, 2).expect("the layer is there");
    assert_eq!((page.total, page.from), (3, 3));
    let items: Vec<(u64, Option<usize>)> = page.items.iter().map(|item| (item.item, item.place)).collect();
    assert_eq!(items, [(parts[2], Some(3))]);
    let all = web::plan::Layer::of(&driver, root.0, 1).expect("the layer is there");
    assert_eq!(all.items.len(), 3);
}

#[tokio::test(start_paused = true)]
async fn a_search_finds_a_text_in_titles_in_what_people_wrote_and_in_why_a_change_was_made() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Parse the header", json!([]), json!([]), "Please.")).await;
    add_item(
        router,
        &item("Other", json!([]), json!([]), "The header parser drops a byte."),
    )
    .await;
    let why = json!({ "why": "The HEADER work is split", "changes": [{ "kind": "tag", "item": 4, "tag": "parser" }] });
    post(router, "/api/v1/items/changes", &why).await;
    let hits = get_json(router, "/api/v1/plan/search?text=header").await;
    let hits = hits["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0]["item"], 2);
    assert_eq!(hits[0]["field"], json!({ "kind": "title" }));
    assert_eq!(hits[0]["snippet"], "Parse the «header»");
    assert_eq!(hits[1]["field"], json!({ "kind": "block", "block": "request" }));
    assert_eq!(hits[1]["snippet"], "The «header» parser drops a byte.");
    assert_eq!(hits[2]["field"]["kind"], "why");
    assert_eq!(hits[2]["snippet"], "The «HEADER» work is split");
    let one = get_json(router, "/api/v1/plan/search?text=header&limit=1").await;
    assert_eq!(one["hits"].as_array().unwrap().len(), 1);
    assert_eq!(one["more"], 2);
    assert_eq!(
        ask(router, Method::GET, "/api/v1/plan/search?text=%20").await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test(start_paused = true)]
async fn the_tags_are_counted_with_the_items_that_have_not_ended() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("A", json!([]), json!(["page", "engine"]), "Please.")).await;
    add_item(router, &item("B", json!([]), json!(["page"]), "Please.")).await;
    let cancel = json!({ "why": "Not needed", "changes": [{ "kind": "cancel", "item": 4 }] });
    post(router, "/api/v1/items/changes", &cancel).await;
    assert_eq!(
        get_json(router, "/api/v1/plan/tags").await,
        json!({ "tags": [
            { "tag": "engine", "items": 1, "open": 1 },
            { "tag": "page", "items": 2, "open": 1 },
        ] })
    );
}

#[tokio::test(start_paused = true)]
async fn what_changed_since_a_mark_is_each_item_added_and_each_change_once() {
    let running = running();
    let router = &running.router;
    // The root of the project is #1, A is #3 and B #5, each under a home: each home is added, and then made to depend on
    // its item and the root to depend on it.
    rooted(router, "trial").await;
    add_item(router, &item("A", json!([]), json!([]), "Please.")).await;
    add_item(router, &item("B", json!([3]), json!(["page"]), "Please.")).await;
    let first = get_json(router, "/api/v1/plan/changes").await;
    let lines = first["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 9);
    let added: Vec<&Value> = lines.iter().filter(|line| line["item"] == 5).collect();
    assert_eq!(
        added[0]["what"],
        json!({ "kind": "added", "level": "2", "dependsOn": [3], "tags": ["page"] })
    );
    let mark = first["mark"].as_str().unwrap().to_string();
    assert_eq!(mark, "5,1.2.0,2.1.0,4.1.0");
    // Nothing since.
    let again = get_json(router, &format!("/api/v1/plan/changes?since={mark}")).await;
    assert_eq!(again["lines"], json!([]));
    assert_eq!(again["mark"], mark);
    let changes = json!({ "why": "B is the page's", "changes": [
        { "kind": "title", "item": 5, "title": "B, the page" },
        { "kind": "cancel", "item": 5 },
    ] });
    post(router, "/api/v1/items/changes", &changes).await;
    add_item(router, &item("C", json!([]), json!([]), "Please.")).await;
    let since = get_json(router, &format!("/api/v1/plan/changes?since={mark}")).await;
    let lines = since["lines"].as_array().unwrap();
    let what: Vec<&Value> = lines.iter().map(|line| &line["what"]["kind"]).collect();
    // The root's change to depend on C's home, B's change and cancel, then C's home, which is made to depend on C, and C.
    assert_eq!(
        what,
        [
            &json!("changed"),
            &json!("changed"),
            &json!("cancelled"),
            &json!("added"),
            &json!("changed"),
            &json!("added")
        ]
    );
    assert_eq!(lines[1]["why"], "B is the page's");
    assert_eq!(lines[2]["why"], "B is the page's");
    assert_eq!(lines[5]["item"], 7);
    assert_eq!(since["mark"], "7,1.3.0,2.1.0,4.1.0,5.1.1,6.1.0");
    let after = get_json(router, "/api/v1/plan/changes?since=7,1.3.0,2.1.0,4.1.0,5.1.1,6.1.0").await;
    assert_eq!(after["lines"], json!([]));
    assert_eq!(
        ask(router, Method::GET, "/api/v1/plan/changes?since=x").await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        ask(router, Method::GET, "/api/v1/plan/changes?since=9").await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

// Each change of an item says who made it, the owner or a session, and a text a person wrote to the item with a reason is
// a change of the plan too, said once with the block, the reason and who wrote it; the mark that follows counts it, and
// the mark of before the texts were counted still reads. Fails where a change names no maker or one that is not who made
// it, where a written text is left out or said twice, or where the mark of before is refused.
#[tokio::test(start_paused = true)]
async fn each_change_of_the_plan_says_who_made_it_and_a_text_written_with_a_reason_is_one() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("A", json!([]), json!([]), "Please.")).await;
    let first = get_json(router, "/api/v1/plan/changes").await;
    let mark = first["mark"].as_str().unwrap().to_string();
    // What the page's add wrote, and the add itself, are the owner's: the lines say so.
    for line in first["lines"].as_array().unwrap() {
        assert_eq!(line["by"], json!("Owner"), "{line}");
    }
    let done = (StatusCode::NO_CONTENT, Value::Null);
    let write = json!({
        "kind": "write",
        "block": "opinions",
        "content": "Keep it short.",
        "value": null,
        "why": "The writer wants it short.",
    });
    assert_eq!(
        post_as(router, "/api/v1/works/2/acts", &write, Some("session:architect")).await,
        done
    );
    pass(1000).await;
    let changes =
        json!({ "why": "A is the page's.", "changes": [{ "kind": "title", "item": 2, "title": "A, the page" }] });
    assert_eq!(
        post_as(router, "/api/v1/items/changes", &changes, Some("session:assistant"))
            .await
            .0,
        StatusCode::OK
    );
    let since = get_json(router, &format!("/api/v1/plan/changes?since={mark}")).await;
    let lines = since["lines"].as_array().unwrap();
    let said: Vec<(&Value, &Value, &Value, &Value)> = lines
        .iter()
        .map(|line| (&line["what"]["kind"], &line["what"]["block"], &line["why"], &line["by"]))
        .collect();
    assert_eq!(
        said,
        [
            (
                &json!("written"),
                &json!("opinions"),
                &json!("The writer wants it short."),
                &json!({ "Session": "architect" })
            ),
            (
                &json!("changed"),
                &Value::Null,
                &json!("A is the page's."),
                &json!({ "Session": "assistant" })
            ),
        ]
    );
    // What was given is not given again from the mark that came with it; the mark of before the texts were counted, as
    // the first is, counts none of them and is read as one that read none.
    let next = since["mark"].as_str().unwrap();
    assert_ne!(next, mark);
    assert_eq!(
        get_json(router, &format!("/api/v1/plan/changes?since={next}")).await["lines"],
        json!([])
    );
}

// Whoever plans across projects tells items apart by their project: every read that lists items names it.
#[tokio::test(start_paused = true)]
async fn each_read_that_lists_items_says_the_project_of_each() {
    let running = running();
    let router = &running.router;
    add_item(router, &item("Parse the header", json!([]), json!([]), "Please.")).await;
    add_item(router, &item("Other", json!([2]), json!([]), "Please.")).await;
    let graph = get_json(router, "/api/v1/plan/graph/2").await;
    assert_eq!(graph["item"]["project"], "trial");
    assert_eq!(graph["down"][0]["row"]["project"], "trial");
    let hits = get_json(router, "/api/v1/plan/search?text=header").await;
    assert_eq!(hits["hits"][0]["project"], "trial");
    let changes = get_json(router, "/api/v1/plan/changes").await;
    for line in changes["lines"].as_array().unwrap() {
        assert_eq!(line["project"], "trial");
    }
}
