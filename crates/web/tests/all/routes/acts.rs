//! `POST /api/v1/works/{work}/acts`: what the owner does to a work, each as the engine takes it, or refused with why.

use axum::http::StatusCode;
use serde_json::{Value, json};
use service::Scripted;
use store::Store;

use crate::routes::{
    add_item, edit, get_json, greeted, not_homes, pass, post, post_as, post_text, running, running_compiled,
    running_scripted, set, trial_flow, trial_has_with_words, trial_script,
};

const ACTS: &str = "/api/v1/works/2/acts";

#[tokio::test(start_paused = true)]
async fn each_act_is_taken_as_what_happened_to_the_work() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let done = (StatusCode::NO_CONTENT, Value::Null);
    assert_eq!(post(router, ACTS, &json!({ "kind": "pause" })).await, done);
    assert_eq!(get_json(router, "/api/v1/works/2").await["summary"]["paused"], "owner");
    assert_eq!(post(router, ACTS, &json!({ "kind": "resume" })).await, done);
    let opinion = json!({
        "kind": "write", "block": "opinions", "content": "Keep it short.", "value": null, "why": "The writer wants it short.",
    });
    assert_eq!(post(router, ACTS, &opinion).await, done);
    let page = get_json(router, "/api/v1/works/2").await;
    let kinds: Vec<&str> = (page["steps"].as_array().unwrap().iter())
        .map(|s| s["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["paused", "wrote", "resumed", "run", "paused", "resumed", "wrote"]
    );
    let opinions = &page["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "opinions")
        .unwrap()["versions"];
    assert_eq!(opinions[0]["by"], json!({ "kind": "owner" }));

    assert_eq!(post(router, ACTS, &json!({ "kind": "cancel" })).await, done);
    // It was cancelled when the cancel was kept, as its step says.
    let page = get_json(router, "/api/v1/works/2").await;
    let cancel = (page["steps"].as_array().unwrap().iter())
        .find(|s| s["kind"] == "cancelled")
        .expect("a cancel");
    assert_eq!(
        page["summary"]["now"],
        json!({ "kind": "cancelled", "time": cancel["time"] })
    );
}

#[tokio::test(start_paused = true)]
async fn an_act_that_cannot_be_taken_is_refused_with_why() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let error = |words: &str| json!({ "error": words });
    let unprocessable = StatusCode::UNPROCESSABLE_ENTITY;
    let go_on = |call: u64| json!({ "kind": "goOn", "halt": call });
    assert_eq!(
        post(router, "/api/v1/works/9/acts", &json!({ "kind": "pause" })).await,
        (StatusCode::NOT_FOUND, error("There is no work W9."))
    );
    let write = json!({
        "kind": "write", "block": "code", "content": "fn main() {}", "value": null, "why": "The code is ready.",
    });
    assert_eq!(
        post(router, ACTS, &write).await,
        (unprocessable, error("People do not write the block `code`."))
    );
    assert_eq!(
        post(router, ACTS, &json!({ "kind": "letGo", "cell": "deploy" })).await,
        (unprocessable, error("The flow has no cell `deploy`."))
    );
    // The work waits for the owner's call at the plan's run, and at no cell past its limit: no cell is let go on.
    assert_eq!(
        post(router, ACTS, &json!({ "kind": "letGo", "cell": "build" })).await,
        (
            unprocessable,
            error(
                "The cell `build` is not at its limit: a cell is let go on only where the work waits at it for the \
                 owner past its limit."
            )
        )
    );
    for act in [
        r#"{ "kind": "jump" }"#,
        r#"{ "kind": "pause", "at": 3 }"#,
        r#"{ "kind": "write", "block": "opinions", "content": "Short.", "value": null, "for": "build" }"#,
    ] {
        let (status, json) = post_text(router, ACTS, act).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{act}");
        assert!(
            json["error"].as_str().unwrap().starts_with("The act cannot be read: "),
            "{json}"
        );
    }
    let (status, json) = post_text(router, ACTS, r#"{ "kind": "jump" }"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        json["error"].as_str().unwrap().starts_with("The act cannot be read: "),
        "{json}"
    );

    // The plan's run at its limit is let go on.
    assert_eq!(post(router, ACTS, &go_on(2)).await.0, StatusCode::NO_CONTENT);
    assert_eq!(
        post(router, ACTS, &go_on(2)).await,
        (unprocessable, error("Halt 2 has its result already."))
    );
    // The plan hands in and the build asks for the CI: a tool's call, which is no run at a limit.
    pass(4000).await;
    assert_eq!(
        post(router, ACTS, &go_on(4)).await,
        (
            unprocessable,
            error("Halt 4 is no run at its limit, which is all that is let go on.")
        )
    );
}

// Deleting `wf-agents result` took the act that gave a call its result: the page's route no longer reads it, so a post
// of it is an act that cannot be read, and the call it names is left as it was (the reference is the route's own words
// for an act of a kind it has none of, as for `jump` above).
#[tokio::test(start_paused = true)]
async fn an_act_that_gives_a_call_its_result_cannot_be_read() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let before = get_json(router, "/api/v1/works/2").await;
    let (status, json) = post(router, ACTS, &json!({ "kind": "result", "call": 2, "result": "yes" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{json}");
    assert!(
        json["error"].as_str().unwrap().starts_with("The act cannot be read: "),
        "{json}"
    );
    assert_eq!(get_json(router, "/api/v1/works/2").await, before);
}

/// The trial's script with the review objecting to each of the first four builds: the build goes round three times,
/// which is its limit, and the work waits at it for the owner.
fn objecting() -> service::Script {
    let mut script = trial_script();
    let rounds = &mut script.flows.get_mut("trial").unwrap().rounds;
    let objects = (rounds.iter())
        .find(|r| r.cell == "review" && r.run == 1)
        .unwrap()
        .clone();
    rounds.retain(|r| r.cell != "review" || r.run == 1);
    for run in 2..=4 {
        let mut again = objects.clone();
        again.run = run;
        for hand_in in again.hands_in.iter_mut().flatten() {
            if hand_in.block == "opinions" {
                hand_in.content = Some(format!("Not yet, as review {run} finds."));
            }
        }
        rounds.push(again);
    }
    script
}

// A cell the work waits at past its limit is let go on, as the owner's wait at it says, and the let-go is one of the
// work's steps.
#[tokio::test(start_paused = true)]
async fn a_cell_at_its_limit_is_let_go_on_and_shown_among_the_steps() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let running = running_scripted(Box::new(store), dir, objecting());
    let router = &running.router;
    greeted(router).await;
    let done = (StatusCode::NO_CONTENT, Value::Null);
    assert_eq!(post(router, ACTS, &json!({ "kind": "goOn", "halt": 2 })).await, done);
    let let_go = json!({ "kind": "letGo", "cell": "build" });
    let waits_at_the_build =
        |page: &Value| (page["summary"]["waits"].as_array().unwrap().iter()).any(|w| w["ends"] == let_go);
    let mut waited = false;
    for _ in 0..240 {
        if waits_at_the_build(&get_json(router, "/api/v1/works/2").await) {
            waited = true;
            break;
        }
        pass(250).await;
    }
    assert!(
        waited,
        "the work did not come to wait at the build past its limit within a minute"
    );
    assert_eq!(post(router, ACTS, &let_go).await, done);
    let page = get_json(router, "/api/v1/works/2").await;
    assert!(!waits_at_the_build(&page), "{}", page["summary"]["waits"]);
    let kinds: Vec<&str> = (page["steps"].as_array().unwrap().iter())
        .map(|s| s["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds.iter().filter(|k| **k == "letGo").count(), 1, "{kinds:?}");
}

// What the owner says to a cell or a line, and the option the owner takes for a question, are acts of the route as the
// others are: each is read, handed to the engine with what it names, and refused in words that name it where nothing
// takes it. The trial flow has no question and no cell with words of its own, so each is refused here, and each refusal
// says the line, the cell or the question the act named. An answer is an option and nothing else, a reason with it is
// not an act.
#[tokio::test(start_paused = true)]
async fn words_said_and_an_answer_given_are_taken_as_acts_and_refused_naming_what_they_were_given_to() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let unprocessable = StatusCode::UNPROCESSABLE_ENTITY;
    let say = |to: Value| json!({ "kind": "say", "to": to, "words": "Keep it short." });
    let refused = |words: &str| (unprocessable, json!({ "error": words }));
    assert_eq!(
        post(router, ACTS, &say(json!({ "kind": "line", "line": "drafter" }))).await,
        refused("The flow has no cell on the line `drafter`.")
    );
    assert_eq!(
        post(router, ACTS, &say(json!({ "kind": "cell", "cell": "deploy" }))).await,
        refused("The flow has no cell `deploy`.")
    );
    assert_eq!(
        post(router, ACTS, &say(json!({ "kind": "line", "line": "engineer" }))).await,
        refused("No cell of the line `engineer` has words of its own.")
    );
    assert_eq!(
        post(router, ACTS, &say(json!({ "kind": "cell", "cell": "build" }))).await,
        refused("The words would reach `build`, which has no words of its own.")
    );
    let answer = json!({ "kind": "answer", "question": "check", "version": 1, "option": 2 });
    assert_eq!(
        post(router, ACTS, &answer).await,
        refused("The work has no question `check`.")
    );
    let with_a_reason =
        json!({ "kind": "answer", "question": "check", "version": 1, "option": 2, "why": "It is short." });
    let (status, json) = post(router, ACTS, &with_a_reason).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{json}");
    assert!(
        json["error"].as_str().unwrap().starts_with("The act cannot be read: "),
        "{json}"
    );
}

// What is new to the owner in a work is kept by acts of the route as the others are: following an item, no longer
// following it, and clearing what is new in it up to a place, which a place the work has not reached is refused for. The
// page of the work marks each version as read or not by the same rule: of an item that is not followed every version is
// read, and of one that is, a version written after what the owner cleared is not, whoever wrote it but the owner on
// their own page: what the owner wrote themself is theirs.
#[tokio::test(start_paused = true)]
async fn a_follow_an_unfollow_and_a_clear_are_taken_and_the_page_marks_what_is_new_of_a_followed_item_only() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let done = (StatusCode::NO_CONTENT, Value::Null);
    let opinion = |content: &str| json!({ "kind": "write", "block": "opinions", "content": content, "value": null, "why": "A test writes it." });
    // The architect's session writes: it is not the owner's own, and what it writes after the follow is new.
    let by_a_session = |content: &'static str| async move {
        post_as(router, ACTS, &opinion(content), Some("session:architect")).await
    };
    let reads = |page: &Value| -> Vec<Value> {
        (page["blocks"].as_array().unwrap().iter())
            .find(|b| b["name"] == "opinions")
            .unwrap()["versions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["read"].clone())
            .collect()
    };
    // Written and not followed: it is read.
    assert_eq!(by_a_session("Keep it short.").await, done);
    assert_eq!(reads(&get_json(router, "/api/v1/works/2").await), [json!(true)]);
    // Followed, what stands before the follow is read and what is written after it is new.
    let follow = json!({ "kind": "follow", "why": "I want to watch it." });
    assert_eq!(post(router, ACTS, &follow).await, done);
    assert_eq!(by_a_session("Shorter.").await, done);
    assert_eq!(by_a_session("Shorter still.").await, done);
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(reads(&page), [json!(true), json!(false), json!(false)]);
    assert_eq!(page["summary"]["followed"], json!(true));
    // Followed again it changes nothing, and is no refusal.
    assert_eq!(post(router, ACTS, &follow).await, done);
    // A clear up to a place the work has not reached is refused with why, and keeps nothing.
    let seen = page["summary"]["seen"].as_u64().unwrap();
    let (status, json) = post(router, ACTS, &json!({ "kind": "clear", "upto": seen + 1000 })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert!(
        json["error"].as_str().unwrap().contains("has not reached place"),
        "{json}"
    );
    assert_eq!(reads(&get_json(router, "/api/v1/works/2").await)[2], json!(false));
    // Cleared up to what the page showed, every version it showed is read, and what comes after is not.
    assert_eq!(
        post(router, ACTS, &json!({ "kind": "clear", "upto": seen })).await,
        done
    );
    assert_eq!(reads(&get_json(router, "/api/v1/works/2").await), vec![json!(true); 3]);
    assert_eq!(by_a_session("Again.").await, done);
    assert_eq!(
        reads(&get_json(router, "/api/v1/works/2").await),
        [json!(true), json!(true), json!(true), json!(false)]
    );
    // What the owner writes on their own page is theirs and is not new, though it stands after what was cleared.
    assert_eq!(post(router, ACTS, &opinion("Mine.")).await, done);
    assert_eq!(
        reads(&get_json(router, "/api/v1/works/2").await),
        [json!(true), json!(true), json!(true), json!(false), json!(true)]
    );
    // Not followed any more, nothing is new. Unfollowed again it changes nothing.
    let unfollow = json!({ "kind": "unfollow", "why": "Done with it." });
    assert_eq!(post(router, ACTS, &unfollow).await, done);
    assert_eq!(post(router, ACTS, &unfollow).await, done);
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(reads(&page), vec![json!(true); 5]);
    assert_eq!(page["summary"]["followed"], json!(false));
    // A follow or a clear of a work there is not is refused as every act is.
    for act in [follow, json!({ "kind": "clear", "upto": 1 })] {
        let (status, json) = post(router, "/api/v1/works/9/acts", &act).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{json}");
    }
}

/// The trial flow with a cell of words of its own: the plan has `plan_words`, and its first round hands in the plan and
/// a reply, and the item's card shows the plan.
pub(crate) fn trial_with_words() -> (flow::Compiled, service::Script) {
    trial_with_words_and_card("[\"plan\"]")
}

/// The trial flow with a cell of words of its own, as [`trial_with_words`] gives it, its item's card as `card`
/// writes it.
fn trial_with_words_and_card(card: &str) -> (flow::Compiled, service::Script) {
    // A cell that can be spoken to may ask, so the plan has its questions beside its words.
    let questions = "from = \"answer\"\nrecords_entries = true\ninterrupts = true\nshown = true\n\n[writes]\n\
        text = \"{question}, {version}: {option}, {does}.\"\n\
        asked = \"{question}, {version}: {ask}{options}{recommends}{waits}\"\n\
        asked_anew = \"{question}, {version} for {was}: {ask}{options}{recommends}{waits}\"\n\
        option = \" [{option}. {does}]\"\nrecommends = \" Recommends {option}.\"\nwaits = \" Waits.\"\n\
        goes_on = \" Goes on.\"\nwithdrawn = \"{question}, {version}: {was} withdrawn.{reason}\"\n\
        why = \" Why: {why}\"\n";
    let words = "from = \"words\"\nrecords_entries = true\ninterrupts = true\n\n\
                 [writes]\nowner = \"The owner: {words}\"\nreply = \"{reply}\"\n";
    let source = set(trial_flow(), "blocks/plan_questions.toml", questions);
    let source = set(source, "blocks/plan_words.toml", words);
    // The item's card shows what `card` names.
    let source = edit(
        source,
        "flow.toml",
        "order = [\"plan\", \"build\", \"review\", \"merge\"]",
        &format!("order = [\"plan\", \"build\", \"review\", \"merge\"]\ncard = {card}"),
    );
    let source = edit(
        source,
        "cells/plan.toml",
        "watches = [\"request\"]",
        "watches = [\"request\", \"plan_questions\", \"plan_words\"]",
    );
    let source = edit(
        source,
        "cells/plan.toml",
        "outputs = [\"plan\"]",
        "outputs = [\"plan\", \"plan_questions\", \"plan_words\"]",
    );
    let source = edit(
        source,
        "cells/plan.toml",
        "request = \"last_and_latest\"",
        "request = \"last_and_latest\"\nplan_questions = \"all\"\nplan_words = \"all\"",
    );
    let flow = flow::compile(&source, &trial_has_with_words(&source)).unwrap();
    let script = service::Script::read(
        r#"
        [[flows.trial.rounds]]
        cell = "plan"
        hands_in = [{ block = "plan", content = "The plan." }, { block = "plan_words", content = "Kept it short." }]
        "#,
    )
    .unwrap();
    (flow, script)
}

/// Whether the engine says each version of the plan's words is taken, in the order the versions were written: the
/// owner's words, then the plan's reply.
async fn taken_words(router: &axum::Router) -> Vec<bool> {
    let page = get_json(router, "/api/v1/works/2").await;
    let block = (page["blocks"].as_array().unwrap().iter())
        .find(|b| b["name"] == "plan_words")
        .unwrap_or_else(|| panic!("no plan_words: {page}"));
    (block["versions"].as_array().unwrap().iter())
        .map(|v| v["taken"].as_bool().unwrap_or_else(|| panic!("no taken: {v}")))
        .collect()
}

/// The kinds of the areas of the card the summary of the first item says are new, in order.
fn news_kinds(work: &Value) -> Vec<String> {
    kinds_of(&work["news"])
}

/// The kinds of the messages the summary of the first item says are unread, in order.
fn unread_kinds(work: &Value) -> Vec<String> {
    kinds_of(&work["unreadMessages"])
}

fn kinds_of(regions: &Value) -> Vec<String> {
    (regions.as_array().into_iter().flatten())
        .map(|region| region["kind"].as_str().unwrap().to_string())
        .collect()
}

/// The summary of the work of the first item, once the items give one.
async fn first_work(router: &axum::Router) -> Value {
    for _ in 0..100 {
        let work = get_json(router, "/api/v1/items").await["items"][1]["work"].clone();
        if work["followed"].is_boolean() {
            return work;
        }
        pass(250).await;
    }
    panic!("the items gave no work");
}

/// An item added followed, whose card shows the plan, with its work paused: the command line's way of adding it, which the
/// architect uses.
async fn added_followed(router: &axum::Router) {
    let item = json!({
        "title": "Greet the user",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Greet the user, please.", "value": null }],
        "follow": true,
    });
    assert_eq!(add_item(router, &item).await.0, StatusCode::OK);
    pass(1000).await;
}

// The work's page gives the card of the version its work runs on whole, in the order it names it: each part the page
// shows of every work in its place among the data, by its name as the flow writes it, which marks it as a part, so that
// the page draws each where the card puts it and no part as a section of a datum. Each cell of the outline names its own
// questions and words, by which the page tells a cell's questions or words on the card from a text, never by the
// datum's name. Fails where a part is left out, moved, or given by another name, or where a cell's questions are not
// given.
#[tokio::test(start_paused = true)]
async fn a_works_page_gives_the_parts_of_its_card_in_their_places_marked_as_parts() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (flow, script) = trial_with_words_and_card("[\"@did\", \"plan\", \"@talk\"]");
    let (running, _, _) = running_compiled(
        Box::new(store),
        dir,
        Scripted::new(script).carriers(&crate::routes::projects()),
        flow,
        crate::routes::levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    added_followed(router).await;
    let work = first_work(router).await;
    let number = work["number"].as_u64().expect("the work has a number");
    let page = get_json(router, &format!("/api/v1/works/{number}")).await;
    assert_eq!(page["outline"]["card"], json!(["@did", "plan", "@talk"]), "{page}");
    // The flow's own definition writes its card the same way.
    assert_eq!(page["flow"]["card"], json!(["@did", "plan", "@talk"]), "{page}");
    // The plan asks the owner and is spoken to; the build does neither.
    let cell = |id: &str| {
        let cells = page["outline"]["cells"].as_array().expect("the outline's cells");
        cells
            .iter()
            .find(|c| c["id"] == id)
            .expect("the cell is outlined")
            .clone()
    };
    assert_eq!(cell("plan")["questions"], json!("plan_questions"), "{page}");
    assert_eq!(cell("plan")["words"]["block"], json!("plan_words"), "{page}");
    assert_eq!(cell("build")["questions"], Value::Null, "{page}");
}

// What is new to the owner lowers what the items say of the work, as the page reads them: of an item added followed, the
// plan the card shows is a new section and the reply to the owner's words an unread message, its opening is neither,
// and the item is given again, on the cursor of the page, once a clear of the sections or a mark of the message is kept;
// a clear reads no message and a mark reads no section; one that is refused or repeated changes nothing the page is
// given.
#[tokio::test(start_paused = true)]
async fn what_is_new_and_what_is_unread_are_told_apart_and_a_clear_or_a_mark_gives_the_item_again() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (flow, script) = trial_with_words();
    let (running, _, _) = running_compiled(
        Box::new(store),
        dir,
        Scripted::new(script).carriers(&crate::routes::projects()),
        flow,
        crate::routes::levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let done = (StatusCode::NO_CONTENT, Value::Null);
    added_followed(router).await;
    let work = first_work(router).await;
    assert_eq!(
        (work["followed"].clone(), news_kinds(&work)),
        (json!(true), Vec::<String>::new()),
        "the item's opening is no area"
    );
    // The owner speaks to the plan, and the work goes on: the plan hands in its plan and a reply.
    let say = json!({ "kind": "say", "to": { "kind": "cell", "cell": "plan" }, "words": "Keep it short." });
    assert_eq!(
        post(router, ACTS, &say).await,
        (StatusCode::OK, json!({ "reached": "plan" }))
    );
    // The work is paused, so no run of the plan has been told the words: the page says they are not taken.
    assert_eq!(taken_words(router).await, [false]);
    assert_eq!(post(router, ACTS, &json!({ "kind": "resume" })).await, done);
    let mut work = Value::Null;
    for _ in 0..100 {
        pass(250).await;
        work = get_json(router, "/api/v1/items").await["items"][1]["work"].clone();
        if unread_kinds(&work).iter().any(|entry| entry == "reply") {
            break;
        }
    }
    // A run of the plan has begun from the words, and the engine says so.
    assert_eq!(taken_words(router).await, [true, false]);
    assert_eq!(news_kinds(&work), ["section"], "{work}");
    assert_eq!(unread_kinds(&work), ["reply"], "{work}");
    assert_eq!(work["news"][0]["block"], json!("plan"));
    assert_eq!(work["unreadMessages"][0]["block"], json!("plan_words"));
    // The plan's words are read a page at a time, as the owner's page reads them: the owner's words and the plan's
    // reply, each with what it holds, and a page of one the reply alone, the words before it counted.
    let words = get_json(router, "/api/v1/works/2/words/plan_words").await;
    assert_eq!(
        (words["messages"].clone(), words["earlier"].clone()),
        (json!(2), json!(0)),
        "{words}"
    );
    let said: Vec<(Value, Value)> = (words["versions"].as_array().unwrap().iter())
        .map(|v| (v["version"]["by"]["kind"].clone(), v["version"]["reply"].clone()))
        .collect();
    assert_eq!(
        said,
        [(json!("owner"), json!(false)), (json!("run"), json!(true))],
        "{words}"
    );
    assert!(
        words["versions"][0]["content"]
            .as_str()
            .unwrap()
            .contains("Keep it short."),
        "{words}"
    );
    let one = get_json(router, "/api/v1/works/2/words/plan_words?count=1").await;
    assert_eq!(
        (one["versions"][0]["version"]["reply"].clone(), one["earlier"].clone()),
        (json!(true), json!(1)),
        "{one}"
    );
    // The reply says which of the owner's words it answers, by their number among the block's versions, the run having
    // begun from them; the owner's words answer none, and a page of the reply alone says it as the whole page does.
    let answered: Vec<Value> = (words["versions"].as_array().unwrap().iter())
        .map(|v| v["version"]["repliesTo"].clone())
        .collect();
    assert_eq!(answered, [Value::Null, json!(1)], "{words}");
    assert_eq!(one["versions"][0]["version"]["repliesTo"], json!(1), "{one}");
    // Held where it stands, so that nothing but a clear changes what the items say.
    assert_eq!(post(router, ACTS, &json!({ "kind": "pause" })).await, done);
    pass(20_000).await;
    let first = get_json(router, "/api/v1/items").await;
    let seen = first["items"][1]["work"]["seen"].as_u64().unwrap();
    let items_since = |since: String| async move {
        let page = get_json(router, &format!("/api/v1/items?since={since}")).await;
        let numbers: Vec<u64> = (page["items"].as_array().unwrap().iter())
            .map(|i| i["number"].as_u64().unwrap())
            .collect();
        let work = page["items"].get(0).map_or(Value::Null, |i| i["work"].clone());
        (
            numbers,
            work["followed"].clone(),
            (news_kinds(&work), unread_kinds(&work)),
            page["cursor"].as_str().unwrap().to_string(),
        )
    };
    let cursor = first["cursor"].as_str().unwrap().to_string();
    // A clear up to a place the work has not reached is refused and keeps nothing: nothing is given.
    let refused = json!({ "kind": "clear", "upto": seen + 1000 });
    assert_eq!(post(router, ACTS, &refused).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(items_since(cursor.clone()).await.0, Vec::<u64>::new());
    // Cleared up to what was seen, no section is new, the reply stays unread, the item stays followed, and it is given
    // again.
    let clear = json!({ "kind": "clear", "upto": seen });
    assert_eq!(post(router, ACTS, &clear).await, done);
    let (given, followed, kinds, cursor) = items_since(cursor).await;
    assert_eq!(
        (given, followed, kinds),
        (vec![2], json!(true), (Vec::<String>::new(), vec!["reply".to_string()]))
    );
    // Cleared again, nothing changes, and the item is not given again.
    assert_eq!(post(router, ACTS, &clear).await, done);
    assert_eq!(items_since(cursor.clone()).await.0, Vec::<u64>::new());
    // The reply is read by a mark of it, which the item is given again for, and unread by another; a mark of what
    // stands changes nothing, and a mark of a message the work does not have is refused with why.
    let reply = work["unreadMessages"][0].clone();
    let mark = |read: bool| json!({ "kind": "mark", "of": reply, "read": read });
    assert_eq!(post(router, ACTS, &mark(true)).await, done);
    let (given, followed, kinds, cursor) = items_since(cursor).await;
    assert_eq!(
        (given, followed, kinds),
        (vec![2], json!(true), (Vec::new(), Vec::new()))
    );
    assert_eq!(post(router, ACTS, &mark(true)).await, done);
    assert_eq!(items_since(cursor.clone()).await.0, Vec::<u64>::new());
    assert_eq!(post(router, ACTS, &mark(false)).await, done);
    let (given, _, kinds, cursor) = items_since(cursor).await;
    assert_eq!((given, kinds), (vec![2], (Vec::new(), vec!["reply".to_string()])));
    let (status, json) = post(
        router,
        ACTS,
        &json!({ "kind": "mark", "of": { "kind": "talk", "n": 9 }, "read": true }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
    assert!(json["error"].as_str().unwrap().contains("no such message"), "{json}");
    assert_eq!(items_since(cursor.clone()).await.0, Vec::<u64>::new());
    // Not followed, it shows nothing, and is given again.
    assert_eq!(post(router, ACTS, &json!({ "kind": "unfollow" })).await, done);
    let (given, followed, ..) = items_since(cursor).await;
    assert_eq!((given, followed), (vec![2], json!(false)));
}

// The owner's words to a line of a work that has run nothing, as one added and not let on yet, are taken: the page's
// reading of where they would go names the line's first cell with words, with no reason refused; they are kept as a
// version of that cell's own words, taken by none while the work is paused, and the cell is told them as it first runs
// once the work is let on. Fails where the engine refuses words to a line no cell of which has run, as it once did.
#[tokio::test(start_paused = true)]
async fn words_to_a_line_of_a_work_not_let_on_are_taken_and_the_first_run_of_the_cell_is_told_them() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (flow, script) = trial_with_words();
    let (running, _, _) = running_compiled(
        Box::new(store),
        dir,
        Scripted::new(script).carriers(&crate::routes::projects()),
        flow,
        crate::routes::levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let done = (StatusCode::NO_CONTENT, Value::Null);
    added_followed(router).await;
    let page = get_json(router, "/api/v1/works/2").await;
    let engineer = (page["speaking"].as_array().unwrap().iter())
        .find(|s| s["to"] == json!({ "kind": "line", "line": "engineer" }))
        .unwrap_or_else(|| panic!("the page says nothing of the engineer's line: {page}"));
    assert_eq!(
        (engineer["cell"].clone(), engineer["refused"].clone()),
        (json!("plan"), Value::Null),
        "{page}"
    );
    let say = json!({ "kind": "say", "to": { "kind": "line", "line": "engineer" }, "words": "Keep it short." });
    assert_eq!(
        post(router, ACTS, &say).await,
        (StatusCode::OK, json!({ "reached": "plan" }))
    );
    // The work is paused and has run nothing, so no run of the plan has been told the words, however long it waits.
    pass(20_000).await;
    assert_eq!(taken_words(router).await, [false]);
    assert_eq!(post(router, ACTS, &json!({ "kind": "resume" })).await, done);
    for _ in 0..100 {
        pass(250).await;
        if taken_words(router).await.len() == 2 {
            break;
        }
    }
    // The plan began from the words and answered them.
    assert_eq!(taken_words(router).await, [true, false]);
}

// An item added with `follow` set is followed, and one added without it is not: the command line sets it for the
// items the architect adds, and the owner's page does not. The opening of the item is no area of news either way.
#[tokio::test(start_paused = true)]
async fn an_item_added_followed_is_followed_and_one_added_without_it_is_not() {
    let running = running();
    let router = &running.router;
    let item = |title: &str, follow: Option<bool>| {
        let mut item = json!({
            "title": title,
            "dependsOn": [],
            "project": "trial",
            "flow": "trial",
            "writes": [{ "block": "request", "content": "Do it.", "value": null }],
        });
        if let Some(follow) = follow {
            item["follow"] = json!(follow);
        }
        item
    };
    assert_eq!(add_item(router, &item("Without follow", None)).await.0, StatusCode::OK);
    assert_eq!(
        add_item(router, &item("Not followed", Some(false))).await.0,
        StatusCode::OK
    );
    assert_eq!(add_item(router, &item("Followed", Some(true))).await.0, StatusCode::OK);
    let items = get_json(router, "/api/v1/items").await;
    let followed: Vec<(String, bool, Vec<String>)> = not_homes(&items)
        .into_iter()
        .map(|i| {
            (
                i["title"].as_str().unwrap().to_string(),
                i["work"]["followed"].as_bool().unwrap(),
                news_kinds(&i["work"]),
            )
        })
        .collect();
    assert_eq!(
        followed,
        [
            ("Without follow".to_string(), false, Vec::new()),
            ("Not followed".to_string(), false, Vec::new()),
            ("Followed".to_string(), true, Vec::new()),
        ]
    );
}

// The page of a work and its item agree on what is a reply and what is unread, through a second reply: the owner's own
// words are no reply and no news, the owner's later words read the reply before them, the reply to those words is
// unread, and the number of versions the page marks as replies not read is the number of unread replies the items
// give. Reference: the one definition of a reply (a cell's run writing the cell's words block with something in it
// after the owner spoke there) and the owner's choice in #696 that the owner's words read what came before them,
// applied by hand to the script's two rounds.
#[tokio::test(start_paused = true)]
async fn a_reply_to_later_words_is_unread_and_the_owners_words_read_the_reply_before_them_and_the_page_and_the_item_count_alike()
 {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (flow, _) = trial_with_words();
    let script = service::Script::read(
        r#"
        [[flows.trial.rounds]]
        cell = "plan"
        hands_in = [{ block = "plan", content = "The plan." }, { block = "plan_words", content = "Kept it short." }]

        [[flows.trial.rounds]]
        cell = "plan"
        hands_in = [{ block = "plan", content = "The plan." }, { block = "plan_words", content = "Made it shorter." }]
        "#,
    )
    .unwrap();
    let (running, _, _) = running_compiled(
        Box::new(store),
        dir,
        Scripted::new(script).carriers(&crate::routes::projects()),
        flow,
        crate::routes::levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let done = (StatusCode::NO_CONTENT, Value::Null);
    added_followed(router).await;
    let say = |words: &str| json!({ "kind": "say", "to": { "kind": "cell", "cell": "plan" }, "words": words });
    let new_replies = || async {
        let work = get_json(router, "/api/v1/items").await["items"][1]["work"].clone();
        let page = get_json(router, "/api/v1/works/2").await;
        let marked = (page["blocks"].as_array().unwrap().iter())
            .filter(|b| b["name"] == "plan_words")
            .flat_map(|b| b["versions"].as_array().unwrap().iter())
            .filter(|v| v["reply"] == true && v["read"] == false)
            .count();
        let areas = unread_kinds(&work).iter().filter(|kind| *kind == "reply").count();
        (json!(areas), json!(marked))
    };
    let until = |count: u64| async move {
        for _ in 0..100 {
            pass(250).await;
            if new_replies().await.0 == count {
                break;
            }
        }
    };
    assert_eq!(post(router, ACTS, &say("Keep it short.")).await.0, StatusCode::OK);
    assert_eq!(post(router, ACTS, &json!({ "kind": "resume" })).await, done);
    until(1).await;
    assert_eq!(new_replies().await, (json!(1), json!(1)));
    assert_eq!(post(router, ACTS, &json!({ "kind": "pause" })).await, done);
    pass(20_000).await;
    // The owner speaks again, which reads the reply before the words, and the cell answers again: one reply unread, and
    // the owner's two versions of words are no reply and no news.
    assert_eq!(post(router, ACTS, &say("Shorter.")).await.0, StatusCode::OK);
    assert_eq!(new_replies().await, (json!(0), json!(0)));
    assert_eq!(post(router, ACTS, &json!({ "kind": "resume" })).await, done);
    until(1).await;
    assert_eq!(new_replies().await, (json!(1), json!(1)));
    let page = get_json(router, "/api/v1/works/2").await;
    let words = (page["blocks"].as_array().unwrap().iter())
        .find(|b| b["name"] == "plan_words")
        .unwrap()["versions"]
        .clone();
    let kinds: Vec<(bool, bool)> = (words.as_array().unwrap().iter())
        .map(|v| (v["reply"] == true, v["read"] == true))
        .collect();
    // The owner's words, the first reply (read by the words after it), the owner's words, the second reply (unread).
    assert_eq!(
        kinds,
        [(false, true), (true, true), (false, true), (true, false)],
        "{words}"
    );
}
