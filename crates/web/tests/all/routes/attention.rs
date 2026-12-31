//! `GET /api/v1/attention`: what needs whoever plans the work, what a mark has not seen, answered at once or held open
//! until there is something or the time asked for has passed; and what it counts, as the page counts it.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use decide::run::Failure;
use serde_json::{Value, json};
use service::{Along, CallReply, Queued, Round, RoundReply, Rounds, Scripted, ToolCall, Tools};
use store::{AccountAct, AccountKind, AccountRecord, AccountTaker, ItemChange, Storage, Store, WorkNumber};

use crate::routes::{
    Running, START, add_item, edit, get_json, greeted, levels, not_homes, pass, post, post_as, projects, refused,
    running, running_compiled, running_compiled_flows, running_flow, running_kept, running_on, running_scripted, times,
    trial_dir, trial_flow, trial_has, trial_script, unscripted,
};

/// The trial item's line once its plan's run reached its limit of returns and called the owner, call 2, five and a half
/// seconds in: the item is #2, standing under its home, #1.
fn asked() -> Value {
    json!({
        "kind": "forAPerson",
        "of": { "work": 2, "item": 2, "title": "Greet the user" },
        "since": START + 5500,
        "now": {
            "kind": "waits",
            "at": "plan",
            "on": [{
                "kind": "halt",
                "halt": 2,
                "who": "owner",
                "what": { "kind": "atLimit", "limit": { "of": "returns", "sentBack": 2 } },
                "made": START + 5500,
                "at": null,
                "queuedFor": null,
                "machine": null,
                "held": null,
            }],
        },
        // What it waits on the owner for, as the engine's one list of it says.
        "waits": [{
            "key": "limit",
            "why": "The cell's run had 2 returns sent back, its limit.",
            "ends": { "kind": "goOn", "halt": 2 },
        }],
    })
}

/// The lines of an answer, those of the homes the items stand under left out: a home waits for its item, and stands as a
/// work that waits for items does, which these tests are not about.
fn standing(answer: &Value) -> Vec<Value> {
    (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["of"]["title"] != "Home")
        .cloned()
        .collect()
}

/// An item of the trial flow, added held with no reason, depending on these items.
fn item(title: &str, on: Value) -> Value {
    json!({
        "title": title,
        "dependsOn": on,
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Please.", "value": null }],
    })
}

/// The kinds of the answer's lines, in their order, those of the homes left out ([`standing`]).
fn kinds(answer: &Value) -> Vec<String> {
    standing(answer)
        .iter()
        .map(|line| line["kind"].as_str().unwrap().to_string())
        .collect()
}

/// The answer's mark.
fn mark(answer: &Value) -> String {
    answer["mark"].as_str().unwrap().to_string()
}

// Switching who can release a run changes both reads of the same wait and makes it new to a CLI reader.
#[tokio::test(start_paused = true)]
async fn a_limit_wait_names_the_architect_only_while_the_switch_is_on() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let before = get_json(router, "/api/v1/attention").await;
    assert_eq!(standing(&before), [asked()]);
    let mut seen = mark(&before);

    for (on, architect) in [(true, json!("trial")), (false, Value::Null)] {
        assert_eq!(
            post(
                router,
                "/api/v1/engine/acts",
                &json!({"kind": "architectAnswers", "on": on})
            )
            .await
            .0,
            StatusCode::NO_CONTENT
        );
        let answer = get_json(router, &format!("/api/v1/attention?since={seen}")).await;
        let read = standing(&answer);
        assert_eq!(read.len(), 1, "{answer}");
        assert_eq!(read[0]["waits"].as_array().unwrap().len(), 1);
        assert_eq!(read[0]["waits"][0]["architect"], architect);
        seen = mark(&answer);
        let page = get_json(router, "/api/v1/works/2").await;
        let waits = page["summary"]["waits"].as_array().unwrap();
        assert_eq!(waits.len(), 1);
        assert_eq!(waits[0]["architect"], architect);
    }
}

#[tokio::test(start_paused = true)]
async fn what_stands_is_given_whole_with_no_mark_and_nothing_again_from_the_mark_given_with_it() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let answer = get_json(router, "/api/v1/attention").await;
    assert_eq!(standing(&answer), [asked()]);
    assert_eq!((&answer["whole"], &answer["leftOut"]), (&json!(true), &json!(0)));
    assert!(answer.get("again").is_none(), "{answer}");
    let again = get_json(router, &format!("/api/v1/attention?since={}", mark(&answer))).await;
    assert_eq!(again["lines"], json!([]), "{again}");
    assert_eq!(again["whole"], json!(false));
}

// What stands and is given stays as it was given: it is not given again for the time that passes, however long, and a
// request held open with the mark is not answered for it, but at the time it asked for, with no line. Fails where what
// stands is given again at a time set for it, or where a held request is answered before the time asked for. Paused
// time; a week, and an hour.
#[tokio::test(start_paused = true)]
async fn what_stands_is_not_given_again_for_the_passing_of_time() {
    let running = running();
    let router = running.router.clone();
    greeted(&router).await;
    let first = get_json(&router, "/api/v1/attention").await;
    assert_eq!(standing(&first), [asked()]);
    pass(7 * 24 * 3_600_000).await;
    let later = get_json(&router, &format!("/api/v1/attention?since={}", mark(&first))).await;
    assert_eq!(
        later["lines"],
        json!([]),
        "given again for the time that passed: {later}"
    );
    let since = mark(&later);
    let held =
        tokio::spawn(async move { get_json(&router, &format!("/api/v1/attention?since={since}&wait=3600")).await });
    pass(3_600_000 - 1000).await;
    assert!(
        !held.is_finished(),
        "answered before the time asked for, for a thing that stands"
    );
    pass(2000).await;
    let answer = held.await.unwrap();
    assert_eq!(answer["lines"], json!([]), "{answer}");
    assert_eq!(answer["whole"], json!(false), "{answer}");
}

// What `wait` says waits on the owner is what the page counts in red, thing by thing and work by work, and the
// questions it says the owner may answer ahead are as many as the page counts in orange, read from the same store at
// once. Fails where a wait the page counts is left out of what `wait` gives, or one is given that the page does not
// count. The trial's script asks the owner no question of a cell's own, so that the count in orange is nought on both
// sides.
#[tokio::test(start_paused = true)]
async fn what_wait_gives_as_waiting_on_the_owner_is_what_the_page_counts() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    let plan = script.flows.get_mut("trial").unwrap();
    let mut failing = plan.rounds[0].clone();
    failing.round = 4;
    unscripted(&mut failing);
    failing.took = Default::default();
    failing.fails = Some("The agent's program could not start.".to_string());
    plan.rounds.push(failing);
    let running = running_scripted(Box::new(store), dir, script);
    let router = &running.router;
    greeted(router).await;
    // A second item waits at its limit as well, and the first, let go on, fails its round and is paused by the engine.
    assert_eq!(add_item(router, &item("Second", json!([]))).await.0, StatusCode::OK);
    let open = json!({ "kind": "open", "item": 4 });
    assert_eq!(post(router, "/api/v1/engine/acts", &open).await.0, StatusCode::OK);
    let go_on = json!({ "kind": "goOn", "halt": 2 });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &go_on).await.0,
        StatusCode::NO_CONTENT
    );
    pass(6000).await;
    let items = get_json(router, "/api/v1/items").await;
    let mut counted: BTreeMap<u64, Vec<Value>> = BTreeMap::new();
    let mut ahead = 0;
    for item in not_homes(&items) {
        let work = &item["work"];
        let waits = work["waits"].as_array().unwrap();
        if !waits.is_empty() {
            counted.insert(work["number"].as_u64().unwrap(), waits.clone());
        }
        if !matches!(work["now"]["kind"].as_str(), Some("merged" | "cancelled")) {
            ahead += work["ahead"].as_u64().unwrap();
        }
    }
    assert_eq!(counted.len(), 2, "both works wait on the owner: {items}");
    let answer = get_json(router, "/api/v1/attention").await;
    assert_eq!(answer["leftOut"], json!(0));
    let lines = answer["lines"].as_array().unwrap();
    let given: BTreeMap<u64, Vec<Value>> = (lines.iter())
        .filter(|line| line["kind"] == "forAPerson")
        .map(|line| {
            (
                line["of"]["work"].as_u64().unwrap(),
                line["waits"].as_array().unwrap().clone(),
            )
        })
        .collect();
    assert_eq!(given, counted);
    let asked_ahead: usize = (lines.iter())
        .filter(|line| line["kind"] == "ahead")
        .map(|line| line["questions"].as_array().unwrap().len())
        .sum();
    assert_eq!(asked_ahead as u64, ahead);
}

/// The outside flow as the repository defines it, compiled against what the engine has for it.
fn outside_flow() -> flow::Compiled {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/outside");
    let source = flow::read(&dir).expect("the outside flow is read");
    let has = flow::Has {
        sources: [
            driver::DEPENDENCIES.to_string(),
            driver::RUNNING.to_string(),
            "overseer".to_string(),
        ]
        .into(),
        texts: driver::texts(),
        acts: ["complete".to_string()].into(),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the outside flow compiles")
}

// A step that waits for the overseer alone is a line for the overseer and counts nothing on the owner; once the overseer
// writes that it hands the step to the owner, it is a wait on the owner that the owner ends by writing that the step is
// done, and no line for the overseer. Fails where the work is counted on the owner before it is handed over, where it is
// no line for the overseer, or where the wait the owner is given does not end by writing the block.
#[tokio::test(start_paused = true)]
async fn a_step_is_a_line_for_the_overseer_until_it_is_handed_to_the_owner_and_then_a_wait_on_the_owner() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let carriers = Scripted::new(trial_script()).carriers(&projects());
    let (running, ..) = running_compiled(
        Box::new(store),
        dir,
        carriers,
        outside_flow(),
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let step = json!({
        "title": "Make the runner group",
        "dependsOn": [],
        "project": "trial",
        "flow": "outside",
        "writes": [{ "block": "background", "content": "Make a runner group.", "value": null }],
    });
    assert_eq!(add_item(router, &step).await.0, StatusCode::OK);
    pass(1000).await;
    let open = json!({ "kind": "open", "item": 2 });
    assert_eq!(post(router, "/api/v1/engine/acts", &open).await.0, StatusCode::OK);
    pass(1000).await;
    let answer = get_json(router, "/api/v1/attention").await;
    assert_eq!(kinds(&answer), ["forTheOverseer"], "{answer}");
    assert_eq!(standing(&answer)[0]["blocks"], json!(["outside_step"]));
    assert_eq!(standing(&answer)[0]["of"]["work"], json!(2));
    let handed = json!({
        "kind": "write", "block": "outside_step", "content": "The organisation's owner must make it.",
        "value": "owner", "why": "No one but the organisation's owner may make a runner group.",
    });
    assert_eq!(
        post_as(router, "/api/v1/works/2/acts", &handed, Some("session:overseer"))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    pass(1000).await;
    let answer = get_json(router, "/api/v1/attention").await;
    assert_eq!(kinds(&answer), ["forAPerson"], "{answer}");
    assert_eq!(
        standing(&answer)[0]["waits"],
        json!([{
            "key": "write-owner_done",
            "why": "`owner_done` keeps `owner_done = done` from holding.",
            "ends": { "kind": "write", "block": "owner_done", "value": "done" },
        }]),
        "{answer}"
    );
}

/// The engine over the repository's flow `outside` and the trial flow, so that a step waits behind an item that is a work
/// of an ordinary flow.
fn running_outside_and_trial() -> Running {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let carriers = Scripted::new(trial_script()).carriers(&projects());
    let trial = flow::compile(&trial_flow(), &trial_has(&flow::Source::default())).expect("the trial flow compiles");
    running_compiled_flows(
        Box::new(store),
        dir,
        carriers,
        vec![outside_flow(), trial],
        levels(),
        web::items_cache::BOUND_MS,
    )
    .0
}

/// A step of the flow `outside`, added paused, depending on these items.
fn step(title: &str, on: Value) -> Value {
    json!({
        "title": title,
        "dependsOn": on,
        "project": "trial",
        "flow": "outside",
        "writes": [{ "block": "background", "content": "Make a runner group.", "value": null }],
    })
}

// A step that still waits for an item is a line for the overseer that says which item and how its work stands, as the
// page says it: here the item is a work of an ordinary flow put on hold, which the line carries through the route the
// command line reads. Fails where the step waiting for an item is no line for the overseer, where the item is left out,
// or where its state is not its work's own.
#[tokio::test(start_paused = true)]
async fn a_step_is_given_to_the_overseer_with_the_items_it_still_waits_for_and_how_each_stands() {
    let running = running_outside_and_trial();
    let router = &running.router;
    assert_eq!(
        add_item(router, &item("Install the engine", json!([]))).await.0,
        StatusCode::OK
    );
    assert_eq!(
        add_item(router, &step("Make the group", json!([2]))).await.0,
        StatusCode::OK
    );
    let hold = json!({
        "why": "The engine is installed first.",
        "changes": [{ "kind": "hold", "item": 2, "why": "Wait for the engine to be installed." }],
    });
    assert_eq!(post(router, "/api/v1/items/changes", &hold).await.0, StatusCode::OK);
    pass(1000).await;
    let answer = get_json(router, "/api/v1/attention").await;
    let line = standing(&answer)
        .into_iter()
        .find(|line| line["kind"] == "forTheOverseer")
        .unwrap_or_else(|| panic!("the step waiting for an item is no line for the overseer: {answer}"));
    assert_eq!(line["of"]["item"], json!(4), "{answer}");
    assert_eq!(line["blocks"], json!(["outside_step"]));
    let behind = line["behind"].as_array().unwrap();
    assert_eq!(behind.len(), 1, "{answer}");
    assert_eq!(behind[0]["of"]["item"], json!(2));
    assert_eq!(behind[0]["of"]["title"], json!("Install the engine"));
    // The hold is said with the item it was put on, why, who put it on and when, which the clock of the test makes.
    let mut now = behind[0]["now"].clone();
    assert!(now["hold"]["time"].is_u64(), "{answer}");
    now["hold"].as_object_mut().unwrap().remove("time");
    assert_eq!(
        now,
        json!({
            "kind": "onHold",
            "at": "plan",
            "ran": false,
            "hold": { "from": 2, "reason": "Wait for the engine to be installed.", "by": "Owner" },
            "on": [],
        }),
        "{answer}"
    );
}

// The cases `waits-overseer.json` holds, which the client's state label is held to as well, are what the engine works out
// where a flow can make them: a step that waits for the overseer alone, one that waits for it and an item, and one the
// overseer handed to the owner. Each work's state and what it waits for are those the file gives, and the overseer is
// given a line for it exactly where the file says it waits for the overseer. Fails where a case's serialised wait or
// state is not the engine's own, or where the line is given for the owner's step or left out of the others.
#[tokio::test(start_paused = true)]
async fn the_steps_a_flow_makes_are_the_cases_the_shared_file_says_and_the_overseer_is_given_those_it_says() {
    let running = running_outside_and_trial();
    let router = &running.router;
    for (title, on) in [
        ("Make the first group", json!([])),
        ("Make the second group", json!([2])),
        ("Make the third group", json!([])),
    ] {
        assert_eq!(add_item(router, &step(title, on)).await.0, StatusCode::OK);
    }
    let handed = json!({
        "kind": "write", "block": "outside_step", "content": "The organisation's owner must make it.",
        "value": "owner", "why": "No one but the organisation's owner may make a runner group.",
    });
    assert_eq!(
        post_as(router, "/api/v1/works/6/acts", &handed, Some("session:overseer"))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    pass(1000).await;
    let answer = get_json(router, "/api/v1/attention").await;
    let overseers: Vec<Value> = standing(&answer)
        .into_iter()
        .filter(|line| line["kind"] == "forTheOverseer")
        .map(|line| line["of"]["work"].clone())
        .collect();
    let cases: Vec<Value> = serde_json::from_str(include_str!("../../waits-overseer.json")).unwrap();
    for (name, work) in [
        ("the overseer alone", 2),
        ("the overseer and the items the work depends on", 4),
        ("the owner alone", 6),
    ] {
        let case = cases
            .iter()
            .find(|case| case["name"] == name)
            .unwrap_or_else(|| panic!("the file has no case {name}"));
        let summary = get_json(router, &format!("/api/v1/works/{work}")).await["summary"].clone();
        assert_eq!(summary["state"], case["state"], "{name}: {summary}");
        assert_eq!(summary["now"], case["now"], "{name}");
        assert_eq!(
            summary["waits"].as_array().cloned().unwrap_or_default(),
            case["waits"].as_array().cloned().unwrap_or_default(),
            "{name}"
        );
        assert_eq!(
            overseers.contains(&json!(work)),
            case["overseer"] == json!(true),
            "{name}: {answer}"
        );
    }
}

/// The trial's acts, each of whose rounds is said to wait for the runner `14900k`, its oldest job that has not started
/// created ten milliseconds after the round was given, which no record of the work tells.
struct Queueing {
    acts: Arc<dyn Rounds>,
    began: tokio::time::Instant,
}

impl Rounds for Queueing {
    fn give(&self, round: Round, reply: RoundReply) {
        let saying = reply.saying(round.number);
        let began = self.began;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(10)).await;
            saying.say(Some(Along::Runs {
                at: "https://ci.example/runs/9".to_string(),
                queued_for: Some(Queued {
                    runner: "14900k".to_string(),
                    since: Some(START + began.elapsed().as_millis() as u64),
                }),
            }));
        });
        self.acts.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.acts.stop(round, reply);
    }
}

// A work whose merge takes its project's turn, its act waiting for a runner for forty minutes while another work waits
// for the turn: the round waiting for the runner is given once it has waited the set time, and the turn once the act
// has been under way the set time, each not before, and each says since when what it is about began. Paused time, a
// minute at a step; the set times are 15 and 30 minutes.
#[tokio::test(start_paused = true)]
async fn a_round_waiting_for_a_runner_and_a_turn_held_while_another_waits_are_given_once_they_have_lasted_the_set_time()
{
    let taking = edit(
        trial_flow(),
        "cells/merge.toml",
        "outputs = [\"merged\"]",
        "outputs = [\"merged\"]\ntakes_turn = true",
    );
    let text = std::fs::read_to_string(trial_dir().join("script.toml")).unwrap();
    let long = text.replacen("took = { ms = 500 }", "took = { ms = 2400000 }", 1);
    assert_ne!(long, text, "the script's merge takes half a second");
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(service::Script::read(&long).unwrap()).carriers(&crate::routes::projects());
    let began = tokio::time::Instant::now();
    carriers.acts = Arc::new(Queueing {
        acts: carriers.acts.clone(),
        began,
    });
    let running = running_flow(Box::new(store), dir, carriers, &taking);
    let router = &running.router;
    for title in ["First", "Second"] {
        assert_eq!(add_item(router, &item(title, json!([]))).await.0, StatusCode::OK);
    }
    for work in [2, 4] {
        let open = json!({ "kind": "open", "item": work });
        assert_eq!(post(router, "/api/v1/engine/acts", &open).await.0, StatusCode::OK);
    }
    pass(6000).await;
    for work in [2, 4] {
        let go_on = json!({ "kind": "goOn", "halt": 2 });
        assert_eq!(
            post(router, &format!("/api/v1/works/{work}/acts"), &go_on).await.0,
            StatusCode::NO_CONTENT
        );
    }
    // Until one work holds the turn with its merge and the other waits for it.
    let mut holding = None;
    for _ in 0..400 {
        pass(250).await;
        let items = get_json(router, "/api/v1/items").await;
        for item in items["items"].as_array().unwrap() {
            for waited in item["work"]["now"]["on"].as_array().into_iter().flatten() {
                if waited["kind"] == "turn" {
                    holding = waited["holder"].as_u64();
                }
            }
        }
        if holding.is_some() {
            break;
        }
    }
    let holder = holding.expect("a work came to wait for the turn of the other");
    let summary = get_json(router, &format!("/api/v1/works/{holder}")).await["summary"].clone();
    assert_eq!(
        (&summary["now"]["kind"], &summary["now"]["cell"]),
        (&json!("round"), &json!("merge")),
        "{summary}"
    );
    let under_way = summary["now"]["since"].as_u64().unwrap();
    let of = |answer: &Value, kind: &str| -> Vec<Value> {
        (answer["lines"].as_array().unwrap().iter())
            .filter(|line| line["kind"] == kind)
            .cloned()
            .collect()
    };
    let (mut queued, mut turned) = (false, false);
    for _ in 0..40 {
        pass(60_000).await;
        let now = START + began.elapsed().as_millis() as u64;
        let answer = get_json(router, "/api/v1/attention").await;
        let (runner, turn) = (of(&answer, "queued"), of(&answer, "turn"));
        // The act said it waits for the runner ten milliseconds after it began.
        if now < under_way + 10 + times().queued {
            assert_eq!(runner, Vec::<Value>::new(), "given before its time, at {now}");
        } else {
            assert_eq!(runner.len(), 1, "{answer}");
            assert_eq!(
                (&runner[0]["of"]["work"], &runner[0]["runner"]),
                (&json!(holder), &json!("14900k"))
            );
            assert_eq!(runner[0]["since"], json!(under_way + 10));
            queued = true;
        }
        if now < under_way + times().turn {
            assert_eq!(turn, Vec::<Value>::new(), "given before its time, at {now}");
        } else {
            assert_eq!(turn.len(), 1, "{answer}");
            assert_eq!(
                (&turn[0]["holder"]["work"], &turn[0]["since"], &turn[0]["project"]),
                (&json!(holder), &json!(under_way), &json!("trial"))
            );
            assert_eq!(turn[0]["waiting"].as_array().unwrap().len(), 1);
            turned = true;
            break;
        }
    }
    assert!(queued && turned, "the round and the turn were each given");
}

/// The trial's tools, whose call of the first work, #2, is said to wait for its turn on the machine `14900k` behind the
/// second work, #4, from ten milliseconds after it was made, as a measurement's call does where another work's measurement
/// has the turn; the second work's call is carried out as the script says.
struct Measuring {
    tools: Arc<dyn Tools>,
    began: tokio::time::Instant,
}

impl Tools for Measuring {
    fn call(&self, call: ToolCall, reply: CallReply) {
        if call.work == WorkNumber(2) {
            let saying = reply.saying();
            let began = self.began;
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(10)).await;
                saying.say(Some(Along::WaitsForMachine {
                    machine: "14900k".to_string(),
                    since: START + began.elapsed().as_millis() as u64,
                    behind: Some(service::TurnHeld {
                        work: WorkNumber(4),
                        asking: "call/1".to_string(),
                        measure: "rebuild".to_string(),
                        began: None,
                        too_long_ms: 60_000,
                    }),
                }));
            });
        }
        self.tools.call(call, reply);
    }

    fn withdraw(&self, call: ToolCall, reply: CallReply) {
        self.tools.withdraw(call, reply);
    }
}

// A measurement that waits for its turn on its machine is given once it has waited the set time, and not before, with
// the machine, since when it waits and the work it waits behind, as the page's summary of the work says them; the work
// waits for a machine, which the page does not count as waiting on the owner, and `wait` gives no line of it for the
// owner either. Paused time, a minute at a step; the set time is an hour.
#[tokio::test(start_paused = true)]
async fn a_measurement_waiting_for_its_machine_is_given_once_it_has_waited_the_set_time_as_the_page_says_it() {
    let mut script = trial_script();
    script.tools.get_mut("ci").unwrap().ms = Some(3 * 3_600_000);
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(script).carriers(&crate::routes::projects());
    let began = tokio::time::Instant::now();
    carriers.tools = Arc::new(Measuring {
        tools: carriers.tools.clone(),
        began,
    });
    let running = running_flow(Box::new(store), dir, carriers, &trial_flow());
    let router = &running.router;
    for title in ["First", "Second"] {
        assert_eq!(add_item(router, &item(title, json!([]))).await.0, StatusCode::OK);
    }
    for work in [2, 4] {
        let open = json!({ "kind": "open", "item": work });
        assert_eq!(post(router, "/api/v1/engine/acts", &open).await.0, StatusCode::OK);
    }
    pass(6000).await;
    for work in [2, 4] {
        let go_on = json!({ "kind": "goOn", "halt": 2 });
        assert_eq!(
            post(router, &format!("/api/v1/works/{work}/acts"), &go_on).await.0,
            StatusCode::NO_CONTENT
        );
    }
    // Until the first work's call says it waits for the machine.
    let mut summary = Value::Null;
    for _ in 0..400 {
        pass(250).await;
        summary = get_json(router, "/api/v1/works/2").await["summary"].clone();
        if !summary["now"]["on"][0]["machine"].is_null() {
            break;
        }
    }
    let wait = summary["now"]["on"][0]["machine"].clone();
    assert_eq!(
        (&wait["machine"], &wait["behind"]),
        (&json!("14900k"), &json!(4)),
        "{summary}"
    );
    assert_eq!(
        summary["waits"],
        json!([]),
        "the page counts no wait on the owner: {summary}"
    );
    let since = wait["since"].as_u64().unwrap();
    let mut given = false;
    for _ in 0..70 {
        pass(60_000).await;
        let now = START + began.elapsed().as_millis() as u64;
        let answer = get_json(router, "/api/v1/attention").await;
        let of = |kind: &str| -> Vec<Value> {
            (answer["lines"].as_array().unwrap().iter())
                .filter(|line| line["kind"] == kind && line["of"]["work"] == 2)
                .cloned()
                .collect()
        };
        assert_eq!(of("forAPerson"), Vec::<Value>::new(), "{answer}");
        let machine = of("machine");
        if now < since + times().machine {
            assert_eq!(machine, Vec::<Value>::new(), "given before its time, at {now}");
            continue;
        }
        let page = get_json(router, "/api/v1/works/2").await["summary"].clone();
        assert_eq!(
            page["now"]["on"][0]["machine"], wait,
            "the page says the same wait: {page}"
        );
        assert_eq!(machine.len(), 1, "{answer}");
        assert_eq!(
            (
                &machine[0]["since"],
                &machine[0]["machine"],
                &machine[0]["behind"]["work"]
            ),
            (&json!(since), &json!("14900k"), &json!(4)),
            "{answer}"
        );
        assert_eq!(machine[0]["now"], page["now"], "{answer}");
        given = true;
        break;
    }
    assert!(given, "the wait for the machine was given");
}

#[tokio::test(start_paused = true)]
async fn a_work_the_engine_paused_as_its_round_failed_is_given_with_the_reason_since_it_failed() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    let plan = script.flows.get_mut("trial").unwrap();
    let mut failing = plan.rounds[0].clone();
    failing.round = 4;
    unscripted(&mut failing);
    failing.took = Default::default();
    failing.fails = Some("The agent's program could not start.".to_string());
    plan.rounds.push(failing);
    let running = running_scripted(Box::new(store), dir, script);
    let router = &running.router;
    greeted(router).await;
    let marked = mark(&get_json(router, "/api/v1/attention").await);
    let answer = json!({ "kind": "goOn", "halt": 2 });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &answer).await.0,
        StatusCode::NO_CONTENT
    );
    // The plan's fourth round, begun as the owner let its run go on at 6 seconds, fails a second and a half later.
    pass(2000).await;
    let answer = get_json(router, &format!("/api/v1/attention?since={marked}")).await;
    assert_eq!(
        json!(standing(&answer)),
        json!([{
            "kind": "forAPerson",
            "of": { "work": 2, "item": 2, "title": "Greet the user" },
            "since": START + 7500,
            "now": { "kind": "paused", "at": "plan", "by": "engine", "ran": true, "why": "The round failed. The cause: The agent's program could not start." },
            "waits": [{
                "key": "pause",
                "why": "The engine paused the work. The round failed. The cause: The agent's program could not start.",
                "ends": { "kind": "resume" },
            }],
        }])
    );
}

#[tokio::test(start_paused = true)]
async fn a_request_held_open_is_answered_as_soon_as_something_comes() {
    let running = running();
    let router = running.router.clone();
    assert_eq!(
        add_item(&router, &item("Greet the user", json!([]))).await.0,
        StatusCode::OK
    );
    pass(1000).await;
    let resumed = post(&router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 })).await;
    assert_eq!(resumed.0, StatusCode::OK);
    let marked = mark(&get_json(&router, "/api/v1/attention").await);
    let held =
        tokio::spawn(async move { get_json(&router, &format!("/api/v1/attention?since={marked}&wait=600")).await });
    pass(1000).await;
    assert!(!held.is_finished(), "answered while the plan's rounds were under way");
    pass(4000).await;
    let answer = held.await.unwrap();
    assert_eq!(kinds(&answer), ["forAPerson"], "{answer}");
    assert_eq!(standing(&answer)[0]["of"]["work"], json!(2));
}

// A request held open with no mark, nothing standing as it was asked, gives what came while it was held, from the time
// it was asked: here an item added and opened, whose plan's run comes to wait for the owner at its limit.
#[tokio::test(start_paused = true)]
async fn a_request_held_open_with_no_mark_gives_what_came_while_it_was_held() {
    let running = running();
    let router = running.router.clone();
    let asking = router.clone();
    let held = tokio::spawn(async move { get_json(&asking, "/api/v1/attention?wait=600").await });
    pass(1000).await;
    assert!(!held.is_finished(), "answered with nothing standing");
    greeted(&router).await;
    assert!(held.is_finished(), "what came was not given");
    let answer = held.await.unwrap();
    assert_eq!(answer["whole"], json!(true), "it was asked with no mark: {answer}");
    assert_eq!(kinds(&answer), ["forAPerson"], "{answer}");
}

// A work that ended while a request was held is given, once.
#[tokio::test(start_paused = true)]
async fn a_work_that_ended_while_a_request_was_held_is_given_once() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    // The plan's first round hands in the plan, so that nothing of the work is for a person before it merges.
    unscripted(&mut script.flows.get_mut("trial").unwrap().rounds[0]);
    let running = running_scripted(Box::new(store), dir, script);
    let router = running.router.clone();
    assert_eq!(
        add_item(&router, &item("Greet the user", json!([]))).await.0,
        StatusCode::OK
    );
    let resumed = post(&router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 })).await;
    assert_eq!(resumed.0, StatusCode::OK);
    pass(500).await;
    let marked = mark(&get_json(&router, "/api/v1/attention").await);
    let asking = router.clone();
    let held =
        tokio::spawn(async move { get_json(&asking, &format!("/api/v1/attention?since={marked}&wait=600")).await });
    pass(1000).await;
    assert!(!held.is_finished(), "answered while the work was going on");
    pass(60_000).await;
    assert!(held.is_finished(), "the work never merged, or its merge was not given");
    let answer = held.await.unwrap();
    assert_eq!(kinds(&answer), ["ended"], "{answer}");
    assert_eq!(standing(&answer)[0]["now"]["kind"], "merged", "{answer}");
    let after = get_json(&router, &format!("/api/v1/attention?since={}", mark(&answer))).await;
    assert_eq!(kinds(&after), Vec::<String>::new(), "{after}");
}

#[tokio::test(start_paused = true)]
async fn a_request_held_open_with_nothing_is_answered_with_no_line_once_its_time_has_passed() {
    let running = running();
    let router = running.router.clone();
    let held = tokio::spawn(async move { get_json(&router, "/api/v1/attention?wait=5").await });
    pass(4900).await;
    assert!(!held.is_finished(), "answered before its time");
    pass(200).await;
    let answer = held.await.unwrap();
    assert_eq!(
        (&answer["whole"], &answer["lines"], &answer["leftOut"]),
        (&json!(true), &json!([]), &json!(0)),
        "{answer}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_mark_that_cannot_be_read_or_is_later_than_the_engines_clock_is_refused() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let (status, words) = refused(router, "/api/v1/attention?since=nonsense").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{words}");
    let (status, words) = refused(router, "/api/v1/attention?since=7").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{words}");
    let later = START + 86_400_000;
    let (status, words) = refused(router, &format!("/api/v1/attention?since=m{later}")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{words}");
    assert!(words.contains("later than the engine's clock"), "{words}");
    // A mark of the form before the letter m is no mark.
    let (status, words) = refused(router, "/api/v1/attention?since=1800000000000.1800000300000.0").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{words}");
    assert!(words.contains("is not a mark"), "{words}");
    let (status, words) = refused(router, &format!("/api/v1/attention?wait={}", u64::MAX)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{words}");
    let (status, words) = refused(router, "/api/v1/attention?after=1").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{words}");
}

/// Says this in the item's talk, from this side, as having read up to this message: the answer.
async fn says(router: &axum::Router, item: u64, from: &str, after: u64, text: &str) -> (StatusCode, Value) {
    let to = if from == "owner" { "architect" } else { "owner" };
    let body = json!({ "to": to, "after": after, "text": text });
    // The side is not said: it follows from who says it, the owner on the owner's, a session on the architect's.
    let actor = if from == "owner" { "owner" } else { "session:architect" };
    post_as(router, &format!("/api/v1/items/{item}/talk"), &body, Some(actor)).await
}

/// The answer's lines about a talk.
fn talk_lines(answer: &Value) -> Vec<Value> {
    (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["kind"] == json!("talk"))
        .cloned()
        .collect()
}

// What the owner said in an item's talk is given, with how many messages stand and since when the oldest, for as long as
// the architect has not answered it as having read it, and is gone once it has: given once, and not again for the time
// that passes. The item's work has not begun. Fails where what the owner said is not given, is given again for the time
// that passed, or is given after it was answered.
#[tokio::test(start_paused = true)]
async fn what_the_owner_said_in_a_talk_is_given_until_the_architect_has_read_and_answered_it() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        add_item(router, &item("Greet the user", json!([]))).await.0,
        StatusCode::OK
    );
    pass(1000).await;
    assert_eq!(says(router, 2, "owner", 0, "Why is it paused?").await.0, StatusCode::OK);
    pass(500).await;
    let answer = get_json(router, "/api/v1/attention").await;
    assert_eq!(
        talk_lines(&answer),
        [json!({
            "kind": "talk",
            "of": { "work": 2, "item": 2, "title": "Greet the user" },
            "since": START + 1000,
            "messages": 1,
        })],
        "{answer}"
    );
    let early = get_json(router, &format!("/api/v1/attention?since={}", mark(&answer))).await;
    assert_eq!(talk_lines(&early), Vec::<Value>::new(), "given again at once: {early}");
    pass(7 * 24 * 3_600_000).await;
    let later = get_json(router, &format!("/api/v1/attention?since={}", mark(&early))).await;
    assert_eq!(
        talk_lines(&later),
        Vec::<Value>::new(),
        "given again for the time that passed: {later}"
    );
    assert_eq!(
        says(router, 2, "architect", 1, "It waits for you.").await.0,
        StatusCode::OK
    );
    let after = get_json(router, "/api/v1/attention").await;
    assert_eq!(talk_lines(&after), Vec::<Value>::new(), "{after}");
}

// A request held open is answered as the owner says something in a talk, not when its time has passed, and again as the
// owner says another while the first stands unanswered: the second is new, though the first has stood, and the line
// says both, since the first. Fails where a message wakes no held request, or where a second message said while the
// first stands is not given.
#[tokio::test(start_paused = true)]
async fn a_request_held_open_is_answered_as_the_owner_says_something_in_a_talk_and_again_as_they_say_more() {
    let running = running();
    let router = running.router.clone();
    assert_eq!(
        add_item(&router, &item("Greet the user", json!([]))).await.0,
        StatusCode::OK
    );
    pass(1000).await;
    let marked = mark(&get_json(&router, "/api/v1/attention").await);
    let asking = router.clone();
    let held =
        tokio::spawn(async move { get_json(&asking, &format!("/api/v1/attention?since={marked}&wait=600")).await });
    pass(1000).await;
    assert!(!held.is_finished(), "answered with nothing new");
    assert_eq!(says(&router, 2, "owner", 0, "First.").await.0, StatusCode::OK);
    pass(100).await;
    assert!(held.is_finished(), "a message said in a talk woke no held request");
    let first = held.await.unwrap();
    assert_eq!(kinds(&first), ["talk"], "{first}");
    assert_eq!(
        (&first["lines"][0]["messages"], &first["lines"][0]["since"]),
        (&json!(1), &json!(START + 2000))
    );
    let asking = router.clone();
    let marked = mark(&first);
    let held =
        tokio::spawn(async move { get_json(&asking, &format!("/api/v1/attention?since={marked}&wait=600")).await });
    pass(500).await;
    assert!(!held.is_finished(), "the first message was given again");
    assert_eq!(says(&router, 2, "owner", 0, "Second.").await.0, StatusCode::OK);
    pass(100).await;
    assert!(
        held.is_finished(),
        "a second message said while the first stands was not given"
    );
    let second = held.await.unwrap();
    assert_eq!(kinds(&second), ["talk"], "{second}");
    assert_eq!(
        (&second["lines"][0]["messages"], &second["lines"][0]["since"]),
        (&json!(2), &json!(START + 2000))
    );
}

/// The lines of an answer that say what a work waits on the owner for.
fn for_a_person(answer: &Value) -> Vec<Value> {
    (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["kind"] == json!("forAPerson"))
        .cloned()
        .collect()
}

// A question the architect asked in an item's talk stands since it was asked, whatever the work does after it: said
// again with the same mark it is not given again for what the owner says or the work does, and where one of two
// questions is answered the line is given again, since the one asked first. Fails where the line stands since the
// work's latest activity, so that it is given again at every round of an architect's work as a question that came new.
#[tokio::test(start_paused = true)]
async fn a_question_in_a_talk_stands_since_it_was_asked_and_is_not_given_again_for_what_the_work_does_after_it() {
    let (dir, mut driver) = super::look::opened();
    let home = super::look::home(&mut driver, "trial");
    let (item, number) = super::look::add(&mut driver, ("Greet the user", "trial", "Please."), &[home], &[]);
    for (ask, at) in [
        ("Which case should we study?", START),
        ("Which result should we publish?", START + 500),
    ] {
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
            .happened(work::Time(at), number, engine::Event::AskedInTalk { question })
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
    pass(2000).await;
    assert_eq!(
        says(router, item.0, "owner", 2, "What is ready?").await.0,
        StatusCode::OK
    );
    let answer = get_json(router, "/api/v1/attention").await;
    let lines = for_a_person(&answer);
    assert_eq!(lines.len(), 1, "{answer}");
    assert_eq!(lines[0]["since"], json!(START), "{answer}");
    assert_eq!(lines[0]["waits"].as_array().unwrap().len(), 2, "{answer}");
    // The work does more, and the owner says more: the questions are the same, and stand as they did.
    pass(2000).await;
    assert_eq!(says(router, item.0, "owner", 2, "Is it?").await.0, StatusCode::OK);
    let again = get_json(router, &format!("/api/v1/attention?since={}", mark(&answer))).await;
    assert_eq!(for_a_person(&again), Vec::<Value>::new(), "given again: {again}");
    // The later question answered, one stands, and it is given as a change, since the one asked first.
    let acts = format!("/api/v1/works/{}/acts", number.0);
    let choose = json!({ "kind": "answerItemQuestion", "message": 2, "version": 1, "option": 1 });
    assert_eq!(post(router, &acts, &choose).await.0, StatusCode::NO_CONTENT);
    let changed = get_json(router, &format!("/api/v1/attention?since={}", mark(&again))).await;
    let lines = for_a_person(&changed);
    assert_eq!(lines.len(), 1, "{changed}");
    assert_eq!(lines[0]["since"], json!(START), "{changed}");
    assert_eq!(lines[0]["waits"].as_array().unwrap().len(), 1, "{changed}");
}

// A question a cell asks again in the same words and with the same options is the same thing to the overseer: from the
// mark it was given with it is not given again, and it stands since the version that first asked it so; asked with
// other options, it is given again, since that version. Fails where each version is a new thing, which gives the
// overseer the same question at every round that asks it, or where a change of its options is not given.
#[tokio::test(start_paused = true)]
async fn a_question_a_cell_asks_again_alike_is_not_given_again_and_one_asked_with_other_options_is() {
    let mut reordered = super::remarks::asked("scope", true);
    if let engine::Question::Asked { options, .. } = &mut reordered {
        options.reverse();
    }
    let same = || super::remarks::asked("scope", true);
    let running = super::remarks::asking(vec![vec![same()], vec![same()], vec![reordered]]).await;
    let router = &running.router;
    pass(1000).await;
    let first = get_json(router, "/api/v1/attention").await;
    let lines = for_a_person(&first);
    assert_eq!(lines.len(), 1, "{first}");
    let since = lines[0]["since"].clone();
    assert_eq!(lines[0]["waits"][0]["ends"]["version"], json!(1), "{first}");
    super::remarks::speaks(router).await;
    pass(1000).await;
    let again = get_json(router, &format!("/api/v1/attention?since={}", mark(&first))).await;
    assert_eq!(for_a_person(&again), Vec::<Value>::new(), "given again: {again}");
    let whole = for_a_person(&get_json(router, "/api/v1/attention").await);
    assert_eq!(
        (&whole[0]["since"], &whole[0]["waits"][0]["ends"]["version"]),
        (&since, &json!(2)),
        "asked anew alike, since the first: {whole:?}"
    );
    super::remarks::speaks(router).await;
    pass(1000).await;
    let changed = get_json(router, &format!("/api/v1/attention?since={}", mark(&again))).await;
    let lines = for_a_person(&changed);
    assert_eq!(lines.len(), 1, "{changed}");
    assert_eq!(lines[0]["waits"][0]["ends"]["version"], json!(3), "{changed}");
    assert!(
        lines[0]["since"].as_u64() > since.as_u64(),
        "since the version with other options: {changed}"
    );
}

// What the owner said in a talk stands as what a work waits on the owner for stands: after the lines of faults and before
// those of a turn, among the lines of the same rank by since when. An item's talk begun before its work waited and
// another's begun after stand either side of it. Fails where a talk's line stands before every line of a person's wait or
// after every one.
#[tokio::test(start_paused = true)]
async fn what_the_owner_said_in_a_talk_stands_in_the_rank_of_what_a_work_waits_on_the_owner_for() {
    let running = running();
    let router = &running.router;
    assert_eq!(
        add_item(router, &item("Greet the user", json!([]))).await.0,
        StatusCode::OK
    );
    pass(100).await;
    assert_eq!(says(router, 2, "owner", 0, "Early.").await.0, StatusCode::OK);
    pass(900).await;
    let resumed = post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 })).await;
    assert_eq!(resumed.0, StatusCode::OK);
    pass(5000).await;
    assert_eq!(add_item(router, &item("Another", json!([]))).await.0, StatusCode::OK);
    pass(100).await;
    assert_eq!(says(router, 4, "owner", 0, "Late.").await.0, StatusCode::OK);
    let answer = get_json(router, "/api/v1/attention").await;
    let standing: Vec<(String, u64)> = (answer["lines"].as_array().unwrap().iter())
        .filter(|line| ["talk", "forAPerson"].contains(&line["kind"].as_str().unwrap()))
        .map(|line| {
            (
                line["kind"].as_str().unwrap().to_string(),
                line["of"]["item"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        standing,
        [
            ("talk".to_string(), 2),
            ("forAPerson".to_string(), 2),
            ("talk".to_string(), 4)
        ],
        "{answer}"
    );
}

/// A store whose items stand at a root, as items added before the engine refused one left at a root do: this many items
/// of the trial flow added under a home, which then lets go of them all, as the store keeps it whatever the driver
/// would say of the change.
fn legacy_roots(dir: &Path, items: usize) -> Store {
    let flow = flow::compile(&trial_flow(), &trial_has(&flow::Source::default())).unwrap();
    let store = Store::open(dir.join("store.sqlite")).unwrap();
    let (mut driver, _) = driver::Driver::open(
        Box::new(store),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(2),
        None,
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let home = driver::NewItem {
        title: "Home".to_string(),
        level: Some("2".to_string()),
        default_level: "2".to_string(),
        project: "trial".to_string(),
        flow: "home".to_string(),
        root: true,
        ..driver::NewItem::default()
    };
    let (home, _, _, _) = driver.add(work::Time(START), home, &work::Actor::Owner).unwrap();
    let mut held = Vec::new();
    for n in 1..=items {
        let new = driver::NewItem {
            title: format!("Item {n}"),
            level: Some("2".to_string()),
            default_level: "2".to_string(),
            project: "trial".to_string(),
            flow: "trial".to_string(),
            under: vec![home],
            ..driver::NewItem::default()
        };
        held.push(driver.add(work::Time(START), new, &work::Actor::Owner).unwrap().0);
    }
    drop(driver);
    let mut store = Store::open(dir.join("store.sqlite")).unwrap();
    let lets_go: Vec<_> = held
        .iter()
        .map(|item| (home, ItemChange::NoLongerDependsOn(*item)))
        .collect();
    store
        .change(
            work::Time(START),
            Some("Added before items needed a parent."),
            &lets_go,
            &[],
            None,
        )
        .unwrap();
    store
}

/// A store with an item at a root of its own project that only an item of another project depends on, as the three items
/// of 2026-12-03 stood: #2 of the project `trial` under its home, #1, which then lets go of it, and #4 of the project
/// `other` under its home, #3, which then depends on #2, as the store keeps it whatever the driver would say of the
/// change.
fn cross_project_root(dir: &Path) -> Store {
    let flow = flow::compile(&trial_flow(), &trial_has(&flow::Source::default())).unwrap();
    let store = Store::open(dir.join("store.sqlite")).unwrap();
    let (mut driver, _) = driver::Driver::open(
        Box::new(store),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(2),
        None,
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let mut add = |title: &str, project: &str, flow: &str, root: bool, under: Vec<store::ItemNumber>| {
        let new = driver::NewItem {
            title: title.to_string(),
            level: Some("2".to_string()),
            default_level: "2".to_string(),
            project: project.to_string(),
            flow: flow.to_string(),
            root,
            under,
            ..driver::NewItem::default()
        };
        driver.add(work::Time(START), new, &work::Actor::Owner).unwrap().0
    };
    let home = add("Home", "trial", "home", true, vec![]);
    let trial = add("Item of trial", "trial", "trial", false, vec![home]);
    let other_home = add("Home", "other", "home", true, vec![]);
    let other = add("Item of other", "other", "trial", false, vec![other_home]);
    drop(driver);
    let mut store = Store::open(dir.join("store.sqlite")).unwrap();
    let changes = [
        (home, ItemChange::NoLongerDependsOn(trial)),
        (other, ItemChange::DependsOn(trial)),
    ];
    store
        .change(
            work::Time(START),
            Some("Added before items needed a parent of their own project."),
            &changes,
            &[],
            None,
        )
        .unwrap();
    store
}

/// The one line of the items that stand at a root, as an answer gives it.
#[derive(Debug, PartialEq)]
struct RootsLine {
    /// The items said whole, as (item, ended).
    items: Vec<(u64, bool)>,
    /// How many more there are than those said whole.
    more: u64,
    /// The numbers of the items past those, which the line names.
    others: Vec<u64>,
}

/// The one line of those that stand at a root; none where the answer has no such line.
fn roots_of(answer: &Value) -> Option<RootsLine> {
    let lines: Vec<&Value> = (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["kind"] == "roots")
        .collect();
    assert!(lines.len() <= 1, "the items at a root are one line: {answer}");
    let line = lines.first()?;
    let items = (line["items"].as_array().unwrap().iter())
        .map(|root| (root["of"]["item"].as_u64().unwrap(), root["ended"].as_bool().unwrap()))
        .collect();
    let others = (line["others"].as_array().unwrap().iter())
        .map(|item| item.as_u64().unwrap())
        .collect();
    Some(RootsLine {
        items,
        more: line["more"].as_u64().unwrap(),
        others,
    })
}

// The items that stand at a root, those that ended among them, are one line, those that have not ended first; no item
// the engine added stands at one, and an item on a flow whose items stand at one, as the home is, is not given. Fails
// where an item that ended is left out of the line, or each stands in a line of its own.
#[tokio::test(start_paused = true)]
async fn the_items_at_a_root_are_one_line_with_those_that_ended_among_them() {
    let dir = tempfile::tempdir().unwrap();
    let store = legacy_roots(dir.path(), 2);
    let running = running_on(Box::new(store), dir);
    let router = &running.router;
    // The items are #2 and #3 under the home, #1, which stands at a root as a project's root does, its flow saying its
    // items stand at one, and is in no line.
    let answer = get_json(router, "/api/v1/attention").await;
    assert_eq!(
        roots_of(&answer),
        Some(RootsLine {
            items: vec![(2, false), (3, false)],
            more: 0,
            others: vec![]
        }),
        "{answer}"
    );
    // One of them ends: it stands at the root all the same, after the one that has not.
    let cancel = json!({ "kind": "cancel", "why": "Not needed." });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &cancel).await.0,
        StatusCode::NO_CONTENT
    );
    pass(100).await;
    let answer = get_json(router, "/api/v1/attention").await;
    assert_eq!(
        roots_of(&answer),
        Some(RootsLine {
            items: vec![(3, false), (2, true)],
            more: 0,
            others: vec![]
        }),
        "{answer}"
    );
    // The home comes to depend on the one that has not ended: it stands at a root no longer, though neither item ended
    // nor was reopened. Fails where the dependency added is not checked again.
    let parented = json!({ "why": "Put it under its home.", "changes": [{ "kind": "dependsOn", "item": 1, "on": 3 }] });
    let (status, said) = post(router, "/api/v1/items/changes", &parented).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    pass(100).await;
    let answer = get_json(router, "/api/v1/attention").await;
    assert_eq!(
        roots_of(&answer),
        Some(RootsLine {
            items: vec![(2, true)],
            more: 0,
            others: vec![]
        }),
        "{answer}"
    );
}

// An item only an item of another project depends on stands at a root of its own project, where its own page draws it:
// it is in the line of the items at a root, and the items that have a parent of their own project, and the homes, are
// not. Fails where an item of another project is taken for a parent.
#[tokio::test(start_paused = true)]
async fn an_item_only_an_item_of_another_project_depends_on_is_in_the_line_of_the_items_at_a_root() {
    let dir = tempfile::tempdir().unwrap();
    let store = cross_project_root(dir.path());
    let running = running_on(Box::new(store), dir);
    let answer = get_json(&running.router, "/api/v1/attention").await;
    assert_eq!(
        roots_of(&answer),
        Some(RootsLine {
            items: vec![(2, false)],
            more: 0,
            others: vec![]
        }),
        "{answer}"
    );
}

// The line of the items at a root holds at most `ROOTS` of them whole, those that have not ended first, names the next
// by number, and says how many more there are. Fails where the line grows with the items, or leaves some out without
// saying so.
#[tokio::test(start_paused = true)]
async fn the_line_of_the_items_at_a_root_holds_the_most_and_says_how_many_more_there_are() {
    let dir = tempfile::tempdir().unwrap();
    let store = legacy_roots(dir.path(), web::attention::ROOTS + 3);
    let running = running_on(Box::new(store), dir);
    let answer = get_json(&running.router, "/api/v1/attention").await;
    let line = roots_of(&answer).expect("the items at a root are a line");
    assert_eq!(line.items.len(), web::attention::ROOTS, "{answer}");
    assert_eq!(line.more, 3, "{answer}");
    assert!(line.items.iter().all(|(_, ended)| !ended));
    // The home is #1 and each item stands under it: the three left out are the three after the twenty said whole.
    let first_left_out = web::attention::ROOTS as u64 + 2;
    assert_eq!(
        line.others,
        [first_left_out, first_left_out + 1, first_left_out + 2],
        "{answer}"
    );
}

// What stands past the most a call gives (the README says twenty lines) comes in the calls after it, each line once,
// then nothing: the mark of the cut answer must not hold what it left out, and the next must not give again what was
// given. Twenty-five items, in each of whose talks the owner said something, stand. Passes before the change and after
// it.
#[tokio::test(start_paused = true)]
async fn what_stands_past_the_most_a_call_gives_comes_in_the_calls_after_it_each_line_once() {
    let running = running();
    let router = &running.router;
    for number in 0..25 {
        let added = add_item(router, &item(&format!("Item {number}"), json!([]))).await;
        assert_eq!(added.0, StatusCode::OK, "{}", added.1);
        let item = added.1["item"].as_u64().unwrap();
        assert_eq!(
            says(router, item, "owner", 0, "Is this needed?").await.0,
            StatusCode::OK
        );
    }
    pass(1000).await;
    let first = get_json(router, "/api/v1/attention").await;
    let given = first["lines"].as_array().unwrap().clone();
    assert_eq!(given.len(), 20, "{first}");
    let left = first["leftOut"].as_u64().unwrap();
    assert!(left >= 5, "twenty-five items stand and twenty lines are given: {first}");
    let second = get_json(router, &format!("/api/v1/attention?since={}", mark(&first))).await;
    let rest = second["lines"].as_array().unwrap().clone();
    assert_eq!(rest.len() as u64, left, "what was left out is given next: {second}");
    assert_eq!(second["leftOut"], json!(0), "{second}");
    let mut seen = std::collections::BTreeSet::new();
    for line in given.iter().chain(&rest) {
        assert!(seen.insert(line.to_string()), "a line given twice: {line}");
    }
    let talks = given.iter().chain(&rest).filter(|line| line["kind"] == "talk");
    assert_eq!(talks.count(), 25, "each of the items is given once");
    let third = get_json(router, &format!("/api/v1/attention?since={}", mark(&second))).await;
    assert_eq!((&third["lines"], &third["leftOut"]), (&json!([]), &json!(0)), "{third}");
}

// A mark holds the keys of what stands: a key it has of nothing that stands is dropped from the mark of the answer, and a
// mark with no key gives everything that stands, as a mark of the time alone (`m0`) does. Fails where an old or foreign
// key is carried on in the marks for ever, or where a mark with no keys gives less than all that stands. Fails before the
// change, which has no such form of mark.
#[tokio::test(start_paused = true)]
async fn a_key_in_a_mark_of_nothing_that_stands_is_dropped_and_a_mark_with_no_key_gives_all_that_stands() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let first = get_json(router, "/api/v1/attention").await;
    let keys = |mark: &str| mark.split('-').skip(1).map(str::to_string).collect::<Vec<_>>();
    assert!(
        !keys(&mark(&first)).is_empty(),
        "what stands is held by the mark: {first}"
    );
    let padded = format!("{}-deadbeef", mark(&first));
    let again = get_json(router, &format!("/api/v1/attention?since={padded}")).await;
    assert_eq!(again["lines"], json!([]), "{again}");
    assert_eq!(
        keys(&mark(&again)),
        keys(&mark(&first)),
        "a key of nothing that stands is dropped: {again}"
    );
    let bare = get_json(router, "/api/v1/attention?since=m0").await;
    assert_eq!(standing(&bare), [asked()], "{bare}");
    assert_eq!(bare["whole"], json!(false), "it was asked with a mark: {bare}");
}

// A thing that comes to stand by the passing of time alone, a round that has waited the set time for its runner, wakes a
// request held open with a mark that has not seen it, when it comes and not before, and then a request held open with
// the mark of that answer is not answered for it again: it is answered at the time it asked for, with no line. Fails
// where the held request does not wake at the time the thing comes to stand, or is woken again for the same thing, which
// the repeat the work removed did every five minutes. Paused time; the set time is fifteen minutes and the work's merge
// takes forty.
#[tokio::test(start_paused = true)]
async fn a_thing_that_comes_to_stand_by_time_alone_wakes_a_held_request_once() {
    let text = std::fs::read_to_string(trial_dir().join("script.toml")).unwrap();
    let long = text.replacen("took = { ms = 500 }", "took = { ms = 2400000 }", 1);
    assert_ne!(long, text, "the script's merge takes half a second");
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(service::Script::read(&long).unwrap()).carriers(&crate::routes::projects());
    carriers.acts = Arc::new(Queueing {
        acts: carriers.acts.clone(),
        began: tokio::time::Instant::now(),
    });
    let running = running_flow(Box::new(store), dir, carriers, &trial_flow());
    let router = running.router.clone();
    assert_eq!(
        add_item(&router, &item("Greet the user", json!([]))).await.0,
        StatusCode::OK
    );
    assert_eq!(
        post(&router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 }))
            .await
            .0,
        StatusCode::OK
    );
    pass(6000).await;
    let go_on = json!({ "kind": "goOn", "halt": 2 });
    assert_eq!(
        post(&router, "/api/v1/works/2/acts", &go_on).await.0,
        StatusCode::NO_CONTENT
    );
    // The merge is under way, and nothing waits for the runner yet: all that stands is in the mark.
    pass(60_000).await;
    let first = get_json(&router, "/api/v1/attention").await;
    assert!(!kinds(&first).iter().any(|entry| entry == "queued"), "{first}");
    let marked = mark(&first);
    let asking = router.clone();
    let held =
        tokio::spawn(async move { get_json(&asking, &format!("/api/v1/attention?since={marked}&wait=7200")).await });
    pass(13 * 60_000).await;
    assert!(!held.is_finished(), "answered before the round had waited the set time");
    pass(3 * 60_000).await;
    assert!(held.is_finished(), "the round that waited the set time did not wake it");
    let answer = held.await.unwrap();
    assert_eq!(kinds(&answer), ["queued"], "{answer}");
    let marked = mark(&answer);
    let asking = router.clone();
    let held =
        tokio::spawn(async move { get_json(&asking, &format!("/api/v1/attention?since={marked}&wait=600")).await });
    pass(599_000).await;
    assert!(
        !held.is_finished(),
        "woken again for what it was given: {:?}",
        held.is_finished()
    );
    pass(2000).await;
    let answer = held.await.unwrap();
    assert_eq!(kinds(&answer), Vec::<String>::new(), "{answer}");
}

/// The kind, the account it left and the account it took of each line of an answer that tells a move of the agents to
/// another account, in the order they are given.
fn moves_of(answer: &Value) -> Vec<(String, Option<String>, String)> {
    (answer["lines"].as_array().unwrap().iter())
        .filter(|line| line["kind"] == "moved")
        .map(|line| {
            (
                line["since"].to_string(),
                line["from"].as_str().map(str::to_string),
                line["to"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

// The engine's moves to another account are told once, as they come, to a mark that has not seen them: a call with no
// mark is given none, and a mark is given those made at or after its read time, none of the earlier ones, the engine
// reading no further back than the mark. Fails where a move before the mark is given, or one at or after it is not.
#[tokio::test(start_paused = true)]
async fn a_mark_is_told_the_moves_made_since_it_was_read_and_a_call_with_no_mark_none() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let record = |name: &str, what, taker, at: u64| AccountRecord {
        name: name.to_string(),
        what,
        kind: (what == AccountAct::Added).then_some(AccountKind::Token),
        program: (what == AccountAct::Added).then(|| "claude".to_string()),
        at: work::Time(START + at),
        taker,
        left_resets: None,
        left_ceiling: None,
    };
    for kept in [
        record("work", AccountAct::Added, AccountTaker::Owner, 0),
        record("home", AccountAct::Added, AccountTaker::Owner, 1),
        record("work", AccountAct::Taken, AccountTaker::Owner, 2),
        record("home", AccountAct::Taken, AccountTaker::Engine, 1_000),
        record("work", AccountAct::Taken, AccountTaker::Engine, 2_000),
        record("home", AccountAct::Taken, AccountTaker::Engine, 3_000),
    ] {
        store.keep_account(&kept).unwrap();
    }
    let running = running_on(Box::new(store), dir);
    let router = &running.router;
    pass(10_000).await;
    let told = |at: u64| {
        let path = format!("/api/v1/attention?since=m{}", START + at);
        async move { moves_of(&get_json(router, &path).await) }
    };
    let whole = get_json(router, "/api/v1/attention").await;
    assert_eq!(moves_of(&whole), vec![], "a call with no mark is told none: {whole}");
    let at = |ms: u64, from: &str, to: &str| ((START + ms).to_string(), Some(from.to_string()), to.to_string());
    assert_eq!(
        told(1_500).await,
        [at(2_000, "home", "work"), at(3_000, "work", "home")],
        "the moves after the read, oldest first"
    );
    assert_eq!(
        told(3_000).await,
        [at(3_000, "work", "home")],
        "one made at the read is new to it"
    );
    assert_eq!(told(3_001).await, vec![], "a mark after the last move is told none");
    assert_eq!(told(0).await.len(), 3, "a mark before every move is told all three");
}

// A request held open for `wait` is answered as a round meets the account's usage limit, which holds every agent's round.
// Fails where what was gathered for every planner is given again though the engine took something since.
#[tokio::test(start_paused = true)]
async fn a_held_wait_is_answered_as_a_round_meets_the_usage_limit() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    let plan = script.flows.get_mut("trial").unwrap();
    let mut limited = plan.rounds[0].clone();
    limited.round = 4;
    unscripted(&mut limited);
    limited.took = Default::default();
    limited.fails = Some("You've hit your limit.".to_string());
    limited.failure = Some(Failure::UsageLimit);
    limited.resets = Some(START + 3_600_000);
    plan.rounds.push(limited);
    let running = running_scripted(Box::new(store), dir, script);
    let router = running.router.clone();
    greeted(&router).await;
    let marked = mark(&get_json(&router, "/api/v1/attention").await);
    let asking = router.clone();
    let held =
        tokio::spawn(async move { get_json(&asking, &format!("/api/v1/attention?since={marked}&wait=3600")).await });
    pass(100).await;
    assert!(!held.is_finished(), "answered with nothing new standing");
    let go_on = json!({ "kind": "goOn", "halt": 2 });
    assert_eq!(
        post(&router, "/api/v1/works/2/acts", &go_on).await.0,
        StatusCode::NO_CONTENT
    );
    pass(3000).await;
    assert!(held.is_finished(), "the usage limit did not wake the held request");
    let answer = held.await.unwrap();
    let kinds: Vec<&Value> = (answer["lines"].as_array().unwrap().iter())
        .map(|line| &line["kind"])
        .collect();
    assert_eq!(kinds, [&json!("agents")], "{answer}");
}

/// The trial's tools, each of whose calls is said to wait until its work goes on again, as the service says of a call
/// of `run_tests` made for a work that is held back.
struct Resuming(Arc<dyn Tools>);

impl Tools for Resuming {
    fn call(&self, call: ToolCall, reply: CallReply) {
        reply.saying().say(Some(Along::WaitingForResume));
        self.0.call(call, reply);
    }

    fn withdraw(&self, call: ToolCall, reply: CallReply) {
        self.0.withdraw(call, reply);
    }
}

// A work outside the running scope whose call waits until the work goes on is out of scope, in its state and at its
// cell, since nothing is carried out for it. Fails where the page is told that the call is under way.
#[tokio::test(start_paused = true)]
async fn a_call_that_waits_for_its_work_to_go_on_leaves_the_work_out_of_scope() {
    let mut script = trial_script();
    script.tools.get_mut("ci").unwrap().ms = Some(3_600_000);
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(script).carriers(&crate::routes::projects());
    carriers.tools = Arc::new(Resuming(carriers.tools.clone()));
    let running = running_flow(Box::new(store), dir, carriers, &trial_flow());
    let router = &running.router;
    assert_eq!(add_item(router, &item("First", json!([]))).await.0, StatusCode::OK);
    let act = |kind: &str| json!({ "kind": kind, "item": 2 });
    assert_eq!(
        post(router, "/api/v1/engine/acts", &act("open")).await.0,
        StatusCode::OK
    );
    pass(6000).await;
    let go_on = json!({ "kind": "goOn", "halt": 2 });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &go_on).await.0,
        StatusCode::NO_CONTENT
    );
    pass(20_000).await;
    let summary = async || get_json(router, "/api/v1/works/2").await["summary"].clone();
    let before = summary().await;
    assert_eq!(before["state"], "calling", "{before}");
    assert_eq!(
        post(router, "/api/v1/engine/acts", &act("close")).await.0,
        StatusCode::NO_CONTENT
    );
    pass(2000).await;
    let after = summary().await;
    assert_eq!(after["state"], "outOfScope", "{after}");
    let cells = after["cells"].as_array().unwrap();
    assert!(cells.iter().all(|cell| cell["state"] != "calling"), "{after}");
}
