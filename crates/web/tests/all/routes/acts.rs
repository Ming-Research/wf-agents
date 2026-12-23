//! `POST /api/v1/works/{work}/acts`: what the owner does to a work, each as the engine takes it, or refused with why.

use axum::http::StatusCode;
use serde_json::{Value, json};
use service::Scripted;
use store::Store;

use crate::routes::{
    add_item, edit, get_json, greeted, not_homes, pass, post, post_as, post_text, running, running_compiled,
    running_scripted, set, trial_flow, trial_has_with_messages, trial_script,
};

const ACTS: &str = "/api/v1/works/2/acts";

/// Where the owner opens and closes items in the running scope.
const SCOPE: &str = "/api/v1/engine/acts";

/// The owner's opening (`open`) or closing (`close`) of the item of the work at [`ACTS`], #2, in the running scope.
fn scope(kind: &str) -> Value {
    json!({ "kind": kind, "item": 2 })
}

/// Opens the item in the running scope, which answers with what came to run.
async fn open(router: &axum::Router) {
    let (status, body) = post(router, SCOPE, &scope("open")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test(start_paused = true)]
async fn each_act_is_taken_as_what_happened_to_the_work() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let done = (StatusCode::NO_CONTENT, Value::Null);
    let opinion = json!({
        "kind": "write", "block": "opinions", "content": "Keep it short.", "value": null, "why": "The writer wants it short.",
    });
    assert_eq!(post(router, ACTS, &opinion).await, done);
    let page = get_json(router, "/api/v1/works/2").await;
    let kinds: Vec<&str> = (page["steps"].as_array().unwrap().iter())
        .map(|s| s["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["wrote", "run", "wrote"]);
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
        post(router, "/api/v1/works/9/acts", &json!({ "kind": "cancel" })).await,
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
        r#"{ "kind": "cancel", "at": 3 }"#,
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

// Words that are not the owner's wake no cell of a work outside the running scope, and the answer says where it is held.
#[tokio::test(start_paused = true)]
async fn words_of_a_session_to_a_work_held_back_are_answered_as_waiting_where_it_is_held() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    // The plan takes other agents' messages to its line too, which wait while the work is held back.
    let (_, script) = trial_with_messages();
    let source = set(
        source_with_messages("[\"plan\"]"),
        "../data/of_a_line/agent_messages.toml",
        include_str!("../../../../../flow/data/of_a_line/agent_messages.toml"),
    );
    let source = edit(
        source,
        "cells/plan.toml",
        "\"engineer_owner_messages\"]",
        "\"engineer_owner_messages\", \"engineer_agent_messages\"]",
    );
    let source = edit(
        source,
        "cells/plan.toml",
        "engineer_owner_messages = { new_entries = 3 }",
        "engineer_owner_messages = { new_entries = 3 }\nengineer_agent_messages = { new_entries = 3 }",
    );
    let flow = flow::compile(&source, &trial_has_with_messages(&source)).unwrap();
    let (running, _, _) = running_compiled(
        Box::new(store),
        dir,
        replying(script),
        flow,
        crate::routes::levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    added_followed(router).await;
    plan_ran(router).await;
    // What was under way as the scope closed comes to its end, and the work rests held back.
    pass(60_000).await;
    let say = json!({ "kind": "say", "to": { "kind": "cell", "cell": "plan" }, "words": "Keep it short." });
    assert_eq!(
        post_as(router, ACTS, &say, Some("session:architect")).await,
        (StatusCode::OK, json!({ "reached": "plan", "heldAt": "plan" }))
    );
}

// Words said to a cell behind a cell that must run first, of a paused work, wait: the answer says where the work is
// held, and no earlier cell runs for them. Fails where the answer says nothing of waiting or a round begins.
#[tokio::test(start_paused = true)]
async fn words_behind_a_cell_that_must_run_first_wait_on_a_paused_work_which_runs_nothing_for_them() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    // The build takes messages to its line, as the plan does, and the plan before it has never run.
    let source = set(
        source_with_messages("[\"plan\"]"),
        "../data/of_a_line/agent_messages.toml",
        include_str!("../../../../../flow/data/of_a_line/agent_messages.toml"),
    );
    let source = edit(
        source,
        "cells/build.toml",
        "watches = [\"plan\", \"opinions\"]",
        "watches = [\"plan\", \"opinions\", \"engineer_owner_messages\", \"engineer_agent_messages\"]",
    );
    let source = edit(
        source,
        "cells/build.toml",
        "opinions = \"last_and_latest\"",
        "opinions = \"last_and_latest\"\nengineer_owner_messages = { new_entries = 3 }\nengineer_agent_messages = { new_entries = 3 }",
    );
    let flow = flow::compile(&source, &trial_has_with_messages(&source)).unwrap();
    // The plan and the build run, the review fails, which pauses the work, and a new request makes the plan due again.
    let script = service::Script::read(
        "[[flows.trial.rounds]]\ncell = \"review\"\nfails = \"The agent's program could not start.\"\n",
    )
    .unwrap();
    let (running, _, _) = running_compiled(
        Box::new(store),
        dir,
        replying(script),
        flow,
        crate::routes::levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    added_followed(router).await;
    open(router).await;
    pass(5000).await;
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(page["summary"]["now"]["kind"], "paused", "{page}");
    let request = json!({
        "kind": "write", "block": "request", "content": "Greet by name.", "value": null, "why": "A name is wanted.",
    });
    assert_eq!(
        post(router, ACTS, &request).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let runs = |page: &Value| -> Vec<(String, usize)> {
        (page["steps"].as_array().unwrap().iter())
            .filter(|s| s["kind"] == "run")
            .map(|run| {
                (
                    run["cell"].as_str().unwrap().to_string(),
                    run["rounds"].as_array().unwrap().len(),
                )
            })
            .collect()
    };
    let before = runs(&get_json(router, "/api/v1/works/2").await);
    let say = json!({ "kind": "say", "to": { "kind": "cell", "cell": "build" }, "words": "Keep it short." });
    assert_eq!(
        post(router, ACTS, &say).await,
        (StatusCode::OK, json!({ "reached": "build", "heldAt": "plan" }))
    );
    pass(5000).await;
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(runs(&page), before, "{page}");
}

// What the owner says to a cell or a line, and the option the owner takes for a question, are acts of the route as the
// others are: each is read, handed to the engine with what it names, and refused in words that name it where nothing
// takes it. The trial flow has no question and no cell that takes the owner's messages, so each is refused here, and
// each refusal says the line, the cell or the question the act named. An answer is an option and nothing else, a reason
// with it is not an act.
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
        refused("No cell of the line `engineer` takes the owner's messages.")
    );
    assert_eq!(
        post(router, ACTS, &say(json!({ "kind": "cell", "cell": "build" }))).await,
        refused("The message would reach `build`, which takes no messages of the owner's.")
    );
    let answer = json!({ "kind": "answer", "question": "check", "version": 1, "option": 2 });
    assert_eq!(
        post(router, ACTS, &answer).await,
        refused("The work has no question `check`.")
    );
    // A session's reason is read with its answer, and nothing else is.
    let with_a_reason =
        json!({ "kind": "answer", "question": "check", "version": 1, "option": 2, "why": "It is short." });
    assert_eq!(
        post(router, ACTS, &with_a_reason).await,
        refused("The work has no question `check`.")
    );
    let with_words =
        json!({ "kind": "answer", "question": "check", "version": 1, "option": 2, "words": "It is short." });
    let (status, json) = post(router, ACTS, &with_words).await;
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

/// The trial flow with a plan that asks the owner and takes the owner's messages to its line, `engineer`, and its
/// script: the plan's first run hands in the plan; its second, run by the owner's message, replies with the tool
/// `conversation`, and the third, run by the reply's result, hands in the plan again. The item's card shows the plan.
pub(crate) fn trial_with_messages() -> (flow::Compiled, service::Script) {
    let script = service::Script::read(&format!("{}\n{}", plans(1), replies(2, "Kept it short."))).unwrap();
    (trial_with_messages_and_card("[\"plan\"]"), script)
}

/// The round of the plan's nth run that hands in the plan, as the script writes it.
fn plans(run: usize) -> String {
    format!(
        "[[flows.trial.rounds]]\ncell = \"plan\"\nrun = {run}\nhands_in = [{{ block = \"plan\", content = \"The plan.\" }}]\n"
    )
}

/// The rounds of the plan's nth run, which replies to the owner with this text, and of the run its result begins, which
/// hands in the plan, as the script writes them.
fn replies(run: usize, text: &str) -> String {
    let reply = serde_json::json!({ "to": "owner", "text": text });
    format!(
        "[[flows.trial.rounds]]\ncell = \"plan\"\nrun = {run}\nasks = [{{ tool = \"conversation\", input = '{reply}' }}]\n\n{}",
        plans(run + 1)
    )
}

/// The carriers of this script, with the tool `conversation` as the repository's flows give it, by which a line replies
/// to the owner.
pub(crate) fn replying(script: service::Script) -> service::Carriers {
    let mut carriers = Scripted::new(script).carriers(&crate::routes::projects());
    carriers.conversation_tool = Some(
        toml::from_str(include_str!("../../../../../flow/agents/tools/conversation.toml"))
            .expect("the tool `conversation` reads"),
    );
    carriers
}

/// The trial flow of [`trial_with_messages`], its item's card as `card` writes it.
fn trial_with_messages_and_card(card: &str) -> flow::Compiled {
    let source = source_with_messages(card);
    flow::compile(&source, &trial_has_with_messages(&source)).unwrap()
}

/// The files of the flow of [`trial_with_messages_and_card`], before they are compiled.
fn source_with_messages(card: &str) -> flow::Source {
    // A cell that is spoken to may ask, so the plan has its questions beside the owner's messages to its line.
    let questions = "from = \"answer\"\nrecords_entries = true\ninterrupts = true\nshown = true\n\n[writes]\n\
        text = \"{question}, {version}: {option}, {does}.\"\n\
        asked = \"{question}, {version}: {ask}{options}{recommends}{waits}\"\n\
        asked_anew = \"{question}, {version} for {was}: {ask}{options}{recommends}{waits}\"\n\
        option = \" [{option}. {does}]\"\nrecommends = \" Recommends {option}.\"\nwaits = \" Waits.\"\n\
        goes_on = \" Goes on.\"\nwithdrawn = \"{question}, {version}: {was} withdrawn.{reason}\"\n\
        why = \" Why: {why}\"\n";
    let source = set(trial_flow(), "blocks/plan_questions.toml", questions);
    let source = set(
        source,
        "../data/of_a_line/owner_messages.toml",
        include_str!("../../../../../flow/data/of_a_line/owner_messages.toml"),
    );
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
        "watches = [\"request\", \"plan_questions\", \"engineer_owner_messages\"]",
    );
    let source = edit(
        source,
        "cells/plan.toml",
        "outputs = [\"plan\"]",
        "outputs = [\"plan\", \"plan_questions\"]",
    );
    edit(
        source,
        "cells/plan.toml",
        "request = \"last_and_latest\"",
        "request = \"last_and_latest\"\nplan_questions = \"all\"\nengineer_owner_messages = { new_entries = 3 }",
    )
}

/// Opens the item in the running scope until the plan's first run has handed in the plan, then closes it: the plan's
/// line has joined the work, so the owner's words can reach the plan.
async fn plan_ran(router: &axum::Router) {
    let done = (StatusCode::NO_CONTENT, Value::Null);
    let planned = || async {
        let page = get_json(router, "/api/v1/works/2").await;
        (page["blocks"].as_array().unwrap().iter())
            .any(|b| b["name"] == "plan" && b["versions"].as_array().is_some_and(|v| !v.is_empty()))
    };
    open(router).await;
    for _ in 0..100 {
        pass(250).await;
        if planned().await {
            break;
        }
    }
    assert!(planned().await, "the plan did not run within 25 seconds");
    assert_eq!(post(router, SCOPE, &scope("close")).await, done);
}

/// Whether the item's conversation says each of the owner's messages is answered, in the order they were said.
async fn answered(router: &axum::Router) -> Vec<bool> {
    let talk = get_json(router, "/api/v1/items/2/conversation").await;
    (talk["messages"].as_array().unwrap().iter())
        .filter(|m| m["from"] == json!("owner"))
        .map(|m| m["answered"].as_bool().unwrap_or_else(|| panic!("no answered: {m}")))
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

/// An item added followed, whose card shows the plan, with its item outside the running scope: the command line's way of
/// adding it, which the architect uses.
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
// questions, by which the page tells a cell's questions on the card from a text, never by the datum's name. Fails where
// a part is left out, moved, or given by another name, or where a cell's questions are not given.
#[tokio::test(start_paused = true)]
async fn a_works_page_gives_the_parts_of_its_card_in_their_places_marked_as_parts() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = trial_with_messages_and_card("[\"@did\", \"plan\", \"@talk\"]");
    let (running, _, _) = running_compiled(
        Box::new(store),
        dir,
        Scripted::new(trial_script()).carriers(&crate::routes::projects()),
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
    // The plan asks the owner; the build does not.
    let cell = |id: &str| {
        let cells = page["outline"]["cells"].as_array().expect("the outline's cells");
        cells
            .iter()
            .find(|c| c["id"] == id)
            .expect("the cell is outlined")
            .clone()
    };
    assert_eq!(cell("plan")["questions"], json!("plan_questions"), "{page}");
    assert_eq!(cell("build")["questions"], Value::Null, "{page}");
}

// What is new to the owner lowers what the items say of the work, as the page reads them: of an item added followed,
// the plan the card shows is a new section and the line's reply to the owner's message an unread message, its opening
// is neither, and the item is given again, on the cursor of the page, once a clear of the sections or a mark of the
// message is kept; a clear reads no message and a mark reads no section; one that is refused or repeated changes
// nothing the page is given.
#[tokio::test(start_paused = true)]
async fn what_is_new_and_what_is_unread_are_told_apart_and_a_clear_or_a_mark_gives_the_item_again() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (flow, script) = trial_with_messages();
    let (running, _, _) = running_compiled(
        Box::new(store),
        dir,
        replying(script),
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
    // The plan runs once, and the item is closed in the running scope there.
    plan_ran(router).await;
    // The plan's line has joined the work, so the owner's page offers it as one that can take a message.
    assert_eq!(
        get_json(router, "/api/v1/items/2/conversation").await["recipients"],
        json!([{ "role": "architect", "refused": null }, { "role": "engineer", "refused": null }])
    );
    // The owner speaks to the plan, and the work goes on: the plan's line replies with the tool `conversation`, and the
    // run the reply's result begins hands in the plan.
    let say = json!({ "kind": "say", "to": { "kind": "cell", "cell": "plan" }, "words": "Keep it short." });
    assert_eq!(
        post(router, ACTS, &say).await,
        (StatusCode::OK, json!({ "reached": "plan" })),
        "words of the owner's to a cell run it outside the running scope"
    );
    // The item is out of the running scope, and the plan's line has not replied yet: the conversation says the message
    // is not answered.
    assert_eq!(answered(router).await, [false]);
    open(router).await;
    let mut work = Value::Null;
    for _ in 0..100 {
        pass(250).await;
        work = get_json(router, "/api/v1/items").await["items"][1]["work"].clone();
        if unread_kinds(&work).iter().any(|entry| entry == "talk") {
            break;
        }
    }
    // The plan's line has replied, and the conversation says the message is answered.
    assert_eq!(answered(router).await, [true]);
    assert_eq!(news_kinds(&work), ["section"], "{work}");
    assert_eq!(unread_kinds(&work), ["talk"], "{work}");
    assert_eq!(work["news"][0]["block"], json!("plan"));
    assert_eq!(work["unreadMessages"][0], json!({ "kind": "talk", "n": 2 }));
    // The conversation is read a page at a time as the owner's page reads it: the owner's message to the plan's line,
    // answered by the line's reply, then the reply to the owner; and a page of one is the reply alone, the message
    // before it counted.
    let path = "/api/v1/items/2/conversation";
    let talk = get_json(router, path).await;
    let line = talk["messages"][1]["from"].clone();
    let said: Vec<(Value, Value, Value, Value)> = (talk["messages"].as_array().unwrap().iter())
        .map(|m| {
            (
                m["from"].clone(),
                m["to"].clone(),
                m["text"].clone(),
                m["answered"].clone(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (json!("owner"), line.clone(), json!("Keep it short."), json!(true)),
            (line.clone(), json!("owner"), json!("Kept it short."), json!(false)),
        ],
        "{talk}"
    );
    assert_eq!(
        (talk["messages"][0]["text"].clone(), talk["earlier"].clone()),
        (json!("Keep it short."), json!(0)),
        "{talk}"
    );
    let one = get_json(router, &format!("{path}?count=1")).await;
    assert_eq!(
        (one["messages"][0]["from"].clone(), one["earlier"].clone()),
        (line, json!(1)),
        "{one}"
    );
    // Held where it stands, so that nothing but a clear changes what the items say.
    assert_eq!(post(router, SCOPE, &scope("close")).await, done);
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
        (vec![2], json!(true), (Vec::<String>::new(), vec!["talk".to_string()]))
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
    assert_eq!((given, kinds), (vec![2], (Vec::new(), vec!["talk".to_string()])));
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

// The owner's words to a line of a work that has run nothing, as one added and not opened yet, are refused: no cell of
// the line has joined the work. The page's reading of where they would go names no cell and says why, the act is
// refused in the same words, and nothing of them is kept in the item's conversation. Fails where words to a line no
// cell of which has run are taken, as they once were.
#[tokio::test(start_paused = true)]
async fn words_to_a_line_of_a_work_that_has_run_nothing_are_refused_and_kept_nowhere() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (flow, script) = trial_with_messages();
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
    let page = get_json(router, "/api/v1/works/2").await;
    let engineer = (page["speaking"].as_array().unwrap().iter())
        .find(|s| s["to"] == json!({ "kind": "line", "line": "engineer" }))
        .unwrap_or_else(|| panic!("the page says nothing of the engineer's line: {page}"));
    let why = "the line `engineer` has not started or no longer has a task that can take messages";
    assert_eq!(
        (engineer["cell"].clone(), engineer["refused"].clone()),
        (Value::Null, json!(why)),
        "{page}"
    );
    let say = json!({ "kind": "say", "to": { "kind": "line", "line": "engineer" }, "words": "Keep it short." });
    let refused =
        json!({ "error": "The line `engineer` has not started or no longer has a task that can take messages." });
    assert_eq!(
        post(router, ACTS, &say).await,
        (StatusCode::UNPROCESSABLE_ENTITY, refused)
    );
    let talk = get_json(router, "/api/v1/items/2/conversation").await;
    assert_eq!(talk["messages"], json!([]), "{talk}");
    // The owner's page offers the architect and the engineer's line, which cannot take a message yet and says why; the
    // reviewer's line, no cell of which takes the owner's messages, is not offered.
    assert_eq!(
        talk["recipients"],
        json!([{ "role": "architect", "refused": null }, { "role": "engineer", "refused": why }]),
        "{talk}"
    );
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

// The page of a work and its item agree on what is unread, through a second reply: the owner's own messages are no
// reply and no news, the owner's later message reads the line's reply before it, the reply to that message is unread,
// the work's page and the items give the same unread replies, and the conversation holds the four messages in turn.
// Reference: news reads a message to the owner as read once the owner said something later to its sender, the owner's
// choice in #696 that the owner's words read what came before them, applied by hand to the script's two runs that
// reply; the plan's first run, before the owner speaks, replies to nothing.
#[tokio::test(start_paused = true)]
async fn a_reply_to_later_words_is_unread_and_the_owners_words_read_the_reply_before_them_and_the_page_and_the_item_count_alike()
 {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let (flow, _) = trial_with_messages();
    let script = [plans(1), replies(2, "Kept it short."), replies(4, "Made it shorter.")].join("\n");
    let script = service::Script::read(&script).unwrap();
    let (running, _, _) = running_compiled(
        Box::new(store),
        dir,
        replying(script),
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
        let replies = |work: &Value| unread_kinds(work).iter().filter(|kind| *kind == "talk").count();
        (json!(replies(&work)), json!(replies(&page["summary"])))
    };
    let until = |count: u64| async move {
        for _ in 0..100 {
            pass(250).await;
            if new_replies().await.0 == count {
                break;
            }
        }
    };
    plan_ran(router).await;
    assert_eq!(post(router, ACTS, &say("Keep it short.")).await.0, StatusCode::OK);
    open(router).await;
    until(1).await;
    assert_eq!(new_replies().await, (json!(1), json!(1)));
    assert_eq!(post(router, SCOPE, &scope("close")).await, done);
    pass(20_000).await;
    // The owner speaks again, which reads the reply before the message, and the line replies again: one reply unread,
    // and the owner's two messages are no reply and no news.
    assert_eq!(post(router, ACTS, &say("Shorter.")).await.0, StatusCode::OK);
    assert_eq!(new_replies().await, (json!(0), json!(0)));
    open(router).await;
    until(1).await;
    assert_eq!(new_replies().await, (json!(1), json!(1)));
    // The conversation holds the owner's message, the first reply, the owner's message and the second reply, by their
    // numbers in the talk; of the replies the item says only the second is unread, the first read by the message after
    // it.
    let talk = get_json(router, "/api/v1/items/2/conversation").await;
    let said: Vec<(bool, Value)> = (talk["messages"].as_array().unwrap().iter())
        .map(|m| (m["from"] == json!("owner"), m["n"].clone()))
        .collect();
    assert_eq!(
        said,
        [(true, json!(1)), (false, json!(2)), (true, json!(3)), (false, json!(4))],
        "{talk}"
    );
    let work = get_json(router, "/api/v1/items").await["items"][1]["work"].clone();
    let unread: Vec<Value> = (work["unreadMessages"].as_array().unwrap().iter())
        .map(|r| r["n"].clone())
        .collect();
    assert_eq!(unread, [json!(4)], "{work}");
}

// The owner or the overseer ends the agent's round under way, with why: the round fails as ended, by whom and why, and
// is given again at once, which hands in the plan. Fails where the stopped round is read as a return that dealt with
// what ran it, the work pauses, the act is taken from another session or with no why, or a work with no round under
// way is ended.
#[tokio::test(start_paused = true)]
async fn a_round_ended_by_hand_fails_as_ended_and_is_given_again() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let script =
        service::Script::read("[[flows.trial.rounds]]\ncell = \"plan\"\nrun = 1\ntook = { ms = 600000 }\n").unwrap();
    let running = running_scripted(Box::new(store), dir, script);
    let router = &running.router;
    added_followed(router).await;
    let end = |why: &str| json!({ "kind": "endRound", "why": why });
    let refused = |(status, body): (StatusCode, Value), words: &str| {
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(
            body["error"].as_str().is_some_and(|error| error.contains(words)),
            "{body}"
        );
    };
    refused(
        post(router, ACTS, &end("It hangs.")).await,
        "no round of an agent under way",
    );
    open(router).await;
    pass(1000).await;
    refused(
        post_as(router, ACTS, &end("It hangs."), Some("session:architect")).await,
        "The owner ends a round, or the overseer for them.",
    );
    refused(post(router, ACTS, &end(" ")).await, "A round is ended with why.");
    assert_eq!(
        post_as(router, ACTS, &end("It hangs."), Some("session:overseer")).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    pass(5000).await;
    let page = get_json(router, "/api/v1/works/2").await;
    let steps = page["steps"].as_array().unwrap();
    let run = steps.iter().find(|s| s["kind"] == "run" && s["run"] == 1).unwrap();
    let rounds = run["rounds"].as_array().unwrap();
    assert_eq!(rounds.len(), 2, "{run}");
    assert_eq!(rounds[0]["back"]["failure"], "ended", "{run}");
    assert!(
        rounds[0]["back"]["why"]
            .as_str()
            .unwrap()
            .contains("The overseer ended the round"),
        "{run}"
    );
    assert_eq!(
        rounds[0]["askedToEnd"],
        json!({ "actor": { "Session": "overseer" }, "why": "It hangs.", "cameBackFirst": false }),
        "{run}"
    );
    assert_eq!(rounds[1]["back"]["kind"], "handedIn", "{run}");
    assert_ne!(page["summary"]["paused"], "engine", "{page}");
}

// An act of the engine's own under way, the merge, is not ended by hand: the refusal says there is no agent's round,
// and the merge goes on. Fails where it is taken, or the merge is stopped or given again.
#[tokio::test(start_paused = true)]
async fn an_act_of_the_engines_own_under_way_is_not_ended_by_hand() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let script = service::Script::read(
        "[[flows.trial.rounds]]\ncell = \"review\"\nhands_in = [{ block = \"verdict\", value = \"yes\" }]\n\n\
         [[flows.trial.rounds]]\ncell = \"merge\"\ntook = { ms = 600000 }\n",
    )
    .unwrap();
    let running = running_scripted(Box::new(store), dir, script);
    let router = &running.router;
    added_followed(router).await;
    open(router).await;
    pass(20_000).await;
    let merging = |page: &Value| {
        let steps = page["steps"].as_array().unwrap();
        let run = steps.iter().find(|s| s["kind"] == "run" && s["cell"] == "merge");
        run.map(|run| run["rounds"].as_array().unwrap().len())
    };
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(merging(&page), Some(1), "{page}");
    let (status, body) = post(router, ACTS, &json!({ "kind": "endRound", "why": "It hangs." })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(
        body["error"]
            .as_str()
            .is_some_and(|e| e.contains("no round of an agent under way")),
        "{body}"
    );
    pass(1000).await;
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(merging(&page), Some(1), "{page}");
}

// The owner or the overseer cancels one measurement of a call of the tests under way, with why, naming its place where
// the call names it twice. Fails where another session cancels one, a cancel with no why is taken, a name the call does
// not measure or a name it measures twice with no place is taken, or the refusals do not say what the call measures.
#[tokio::test(start_paused = true)]
async fn a_measurement_of_a_call_under_way_is_cancelled_by_its_name_and_place() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let input = r#"{"measure":[{"name":"compare"},{"name":"compare","inputs":{"size":"1"}}]}"#;
    let script = service::Script::read(&format!(
        "[[flows.trial.rounds]]\ncell = \"build\"\nasks = [{{ tool = \"run_tests\", input = '{input}' }}]\n\n\
         [tools.run_tests]\nms = 600000\n"
    ))
    .unwrap();
    let running = running_scripted(Box::new(store), dir, script);
    let router = &running.router;
    added_followed(router).await;
    open(router).await;
    pass(20_000).await;
    let page = get_json(router, "/api/v1/works/2").await;
    let halt = (page["steps"].as_array().unwrap().iter())
        .filter(|step| step["kind"] == "run" && step["cell"] == "build")
        .find_map(|step| step["halts"][0]["halt"].as_u64())
        .unwrap_or_else(|| panic!("no call of the build: {page}"));
    let cancel = |name: &str, place: Option<u64>, why: &str| json!({ "kind": "cancelMeasure", "call": halt, "name": name, "place": place, "why": why });
    let refused = |(status, body): (StatusCode, Value), words: &str| {
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(
            body["error"].as_str().is_some_and(|error| error.contains(words)),
            "{body}"
        );
    };
    let one = cancel("compare", Some(1), "One is enough.");
    refused(
        post_as(router, ACTS, &one, Some("session:architect")).await,
        "The owner cancels a measurement, or the overseer for them.",
    );
    refused(
        post(router, ACTS, &cancel("compare", Some(1), " ")).await,
        "cancelled with why",
    );
    refused(
        post(router, ACTS, &cancel("compare", None, "One is enough.")).await,
        "say which with --place. place 0: compare",
    );
    refused(
        post(router, ACTS, &cancel("other", None, "One is enough.")).await,
        "measures no such measurement: it measures place 0: compare",
    );
    assert_eq!(post(router, ACTS, &one).await, (StatusCode::NO_CONTENT, Value::Null));
}
