//! `POST /api/v1/settings` over the engine's loop, for the slots of each project: a change of a project's slots made on
//! the page is written into the file and put in force through the loop at once, for that project alone. Slots added go
//! to the project's works that wait for one; with fewer, no round under way is stopped, and the engine says more are
//! taken than the project has; whoever listens is told, and the page shows the slots beside the project as the file
//! gives them, with none beside them. A change the loop cannot take is written and answered as not in force, and one
//! that would take away what works that have not ended use is not written.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};
use service::{Application, Changed, Handle, Scripted, Service, Settled, Swap, TokioClock};
use store::{Storage, Store};
use web::Flows;
use web::settings::Install;

use crate::routes::engine::add_let_on;
use crate::routes::{START, get_json, levels, pass, post, projects, trial_dir, trial_flow, trial_has, trial_script};

/// The route of the settings.
const PATH: &str = "/api/v1/settings";

/// The settings' file as the engine starts on it: one slot of each of the two projects of the tests' items.
const FILE: &str = "[agents]\ncommand = \"claude\"\n\n\
                    [projects.trial]\nrepo = \"/repos/trial\"\nmain = \"main\"\nslots = 1\n\n\
                    [projects.other]\nrepo = \"/repos/other\"\nmain = \"main\"\nslots = 1\n";

/// The stand-in for the engine's reading of the settings: the file's tables as they are, refused where a project writes
/// no slots.
fn read(text: &str) -> Result<Value, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    let json = serde_json::to_value(&table).map_err(|e| e.to_string())?;
    for (project, table) in json["projects"].as_object().ok_or("projects: no table")? {
        if table["slots"].as_u64().is_none() {
            return Err(format!("projects.{project}.slots: missing"));
        }
    }
    Ok(json)
}

/// The interface over the engine's loop on the trial flow, started with the one slot of each project [`FILE`] gives, and
/// the routes of the settings over that file; with the way to the loop and the directory the store and the file are in.
fn serving() -> (Router, Handle, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    script.slots = Some(1);
    let flow = flow::compile(&trial_flow(), &trial_has(&flow::Source::default())).unwrap();
    let clock = Arc::new(TokioClock::new(work::Time(START)));
    let carriers = Scripted::new(script).carriers(&projects());
    let (service, inbox) = Service::open(
        Box::new(store),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        carriers,
        clock,
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let handle = service.handle();
    tokio::spawn(service.run(inbox));
    let file = dir.path().join("install.toml");
    std::fs::write(&file, FILE).unwrap();
    let running = Swap::new(read(FILE).unwrap());
    let install = Install {
        file,
        read: Box::new(read),
        running: running.clone(),
        declarations: Box::new(Default::default),
        git: Box::new(|_, _| Err(std::io::Error::other("git is not used here"))),
        programs: Vec::new(),
        raised: Vec::new(),
        keys: vec![web::settings::KeyFacts {
            path: ["projects", "_", "slots"].map(String::from).to_vec(),
            change: web::settings::Change::Count,
            default: web::settings::Fallback::Required,
            least: None,
            at_most: None,
            listed: Vec::new(),
        }],
        // A file the engine would not start with, for the tests of a restart: one that says so in a comment; and one
        // that takes away the project `other`, which the works the test names under way use.
        start: Box::new(|text, judging| web::settings::StartReading {
            faults: if text.contains("# broken") {
                vec!["the file is broken".to_string()]
            } else {
                Vec::new()
            },
            held: Vec::new(),
            taken: (!text.contains("[projects.other]") && !judging.unfinished.is_empty())
                .then(|| "the settings no longer name the project other".to_string()),
            unusable: Vec::new(),
        }),
        ask_models: Box::new(|_, _| Box::pin(async { Err("no program is asked here".to_string()) })),
        // What the engine does with settings put in force: the slots of each project the text gives go through the loop,
        // and what the page shows as running is what the text reads as.
        apply: {
            let handle = handle.clone();
            Box::new(move |text| {
                let (handle, running) = (handle.clone(), running.clone());
                Box::pin(async move {
                    if text.contains("# unfit") {
                        return Err("the carriers cannot take them".to_string());
                    }
                    let read = read(&text)?;
                    let slots: BTreeMap<String, usize> = (read["projects"].as_object().unwrap().iter())
                        .map(|(project, table)| (project.clone(), table["slots"].as_u64().unwrap() as usize))
                        .collect();
                    let commit = {
                        let read = read.clone();
                        move || {
                            running.set(read);
                            Settled {
                                policy: None,
                                slots,
                                children: None,
                                root_level: None,
                                run_pages: Default::default(),
                                engine_project: Scripted::ENGINE_PROJECT.to_string(),
                                host: None,
                                levels: levels(),
                            }
                        }
                    };
                    let application = Application {
                        text,
                        check: Box::new(|_| Ok(())),
                        commit: Box::new(commit),
                    };
                    handle
                        .apply_settings(application)
                        .await
                        .map_err(|refusal| refusal.to_string())
                })
            })
        },
    };
    let flows = Flows::dirs(trial_dir().join("flow"), Box::new(trial_has));
    let router = web::with_works(
        flows,
        handle.clone(),
        levels(),
        projects(),
        crate::routes::times(),
        (
            web::talks::Talks::none(),
            web::overseer_messages::OverseerMessages::none(),
        ),
    )
    .merge(web::settings::router(install, handle.clone()));
    (router, handle, dir)
}

/// The owner sets the slots of the project on the page, against the file as the page reads it now; gives the answer.
async fn set_slots(router: &Router, project: &str, slots: u64) -> (StatusCode, Value) {
    let base = get_json(router, PATH).await["base"].clone();
    let key = format!("projects.{project}.slots");
    let change = json!({ "base": base, "set": [{ "key": key, "value": slots }] });
    post(router, PATH, &change).await
}

/// The slots of the project as the page shows them beside the project: as the file writes them, and what the engine
/// runs with beside them.
async fn shown(router: &Router, project: &str) -> (Value, Value) {
    let page = get_json(router, PATH).await;
    let own = (page["projects"].as_array().expect("the projects"))
        .iter()
        .find(|shown| shown["name"] == project)
        .expect("the project")
        .clone();
    let table = (own["tables"].as_array().expect("its tables"))
        .iter()
        .find(|table| table["name"] == format!("projects.{project}"))
        .expect("the project's own table")
        .clone();
    let slots = (table["keys"].as_array().expect("its keys"))
        .iter()
        .find(|key| key["key"] == "slots")
        .expect("the slots")
        .clone();
    (slots["written"].clone(), slots["running"].clone())
}

/// What the engine says of the project's slots: how many it has, and how many are taken.
async fn engine(router: &Router, project: &str) -> (Value, Value) {
    let engine = get_json(router, "/api/v1/engine").await;
    let slots = (engine["slots"].as_array().expect("the slots of each project"))
        .iter()
        .find(|slots| slots["project"] == project)
        .expect("the project's slots")
        .clone();
    (slots["slots"].clone(), slots["taken"].clone())
}

/// What each of these works does now, by its kind.
async fn now(router: &Router, works: &[u64]) -> Vec<Value> {
    let mut kinds = Vec::new();
    for work in works {
        kinds.push(get_json(router, &format!("/api/v1/works/{work}")).await["summary"]["now"]["kind"].clone());
    }
    kinds
}

// The first work holds the project's only slot. The second has been let on but has not run a round yet.
#[tokio::test(start_paused = true)]
async fn the_work_page_bar_shows_a_wait_for_the_first_slot() {
    let (router, _handle, _dir) = serving();
    add_let_on(&router, "First", 2).await;
    add_let_on(&router, "Second", 4).await;
    pass(1_000).await;

    let page = get_json(&router, "/api/v1/works/4").await;
    let summary = &page["summary"];
    assert_eq!(summary["now"]["on"], json!([{ "kind": "slot" }]), "{summary}");
    assert_eq!(summary["bar"], "s".repeat(96), "{summary}");
}

#[tokio::test(start_paused = true)]
async fn the_slots_set_on_the_page_are_written_and_taken_by_the_engine_at_once() {
    let (router, handle, dir) = serving();
    let router = &router;
    // Each item stands under a home of its own, which is the work before it: the items are the works 2, 4 and 6.
    for (title, work) in [("First", 2), ("Second", 4), ("Third", 6)] {
        add_let_on(router, title, work).await;
    }
    assert_eq!(engine(router, "trial").await, (json!(1), json!(1)));
    assert_eq!(now(router, &[2, 4, 6]).await, ["round", "waits", "waits"]);
    // Three slots of the project: the file holds them, and the two works that waited for one go on at once; the other
    // project's slots stay as they were.
    assert_eq!(
        set_slots(router, "trial", 3).await,
        (
            StatusCode::OK,
            json!({ "said": "projects.trial.slots = 3 instead of 1", "committed": false })
        )
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("install.toml")).unwrap(),
        FILE.replacen("slots = 1", "slots = 3", 1)
    );
    assert_eq!(engine(router, "trial").await, (json!(3), json!(3)));
    assert_eq!(engine(router, "other").await, (json!(1), json!(0)));
    assert_eq!(now(router, &[2, 4, 6]).await, ["round", "round", "round"]);
    assert_eq!(shown(router, "trial").await, (json!("3"), Value::Null));
    // One slot: no round under way is stopped, the engine says three are taken of one, and whoever listens is told,
    // though no work changed.
    let mut changes = handle.changes();
    assert_eq!(set_slots(router, "trial", 1).await.0, StatusCode::OK);
    assert_eq!(engine(router, "trial").await, (json!(1), json!(3)));
    assert_eq!(now(router, &[2, 4, 6]).await, ["round", "round", "round"]);
    let notices: Vec<Changed> = std::iter::from_fn(|| changes.try_recv().ok()).collect();
    let nothing = Changed {
        works: Vec::new(),
        items: false,
        copies: false,
        accounts: false,
        observations: false,
        going: false,
        nightly: false,
        main: false,
    };
    assert_eq!(notices, [nothing]);
    assert_eq!(shown(router, "trial").await, (json!("1"), Value::Null));
}

// A change of one project's slots on the page gives that project's works the slots, and no other project's: with the
// tests' project's one slot taken and its second work waiting, slots added to the other project leave the work waiting,
// and a slot added to its own project lets it on at once. Fails where the slots set of one project are taken as every
// project's, or as another's.
#[tokio::test(start_paused = true)]
async fn the_slots_set_of_one_project_on_the_page_are_that_projects_alone() {
    let (router, _handle, _dir) = serving();
    let router = &router;
    add_let_on(router, "First", 2).await;
    add_let_on(router, "Second", 4).await;
    assert_eq!(now(router, &[2, 4]).await, ["round", "waits"]);
    assert_eq!(set_slots(router, "other", 3).await.0, StatusCode::OK);
    assert_eq!(engine(router, "other").await, (json!(3), json!(0)));
    assert_eq!(engine(router, "trial").await, (json!(1), json!(1)));
    assert_eq!(now(router, &[2, 4]).await, ["round", "waits"]);
    assert_eq!(set_slots(router, "trial", 2).await.0, StatusCode::OK);
    assert_eq!(engine(router, "trial").await, (json!(2), json!(2)));
    assert_eq!(now(router, &[2, 4]).await, ["round", "round"]);
    assert_eq!(shown(router, "other").await, (json!("3"), Value::Null));
}

// Reference: decision a-project-may-have-no-slots. A project's slots set to 0 on the page are written and taken by the
// engine at once: the round under way goes on, the engine says one is taken of none, and the work that waits for a slot
// still waits. Fails where 0 is refused, or taken by the engine as no bound.
#[tokio::test(start_paused = true)]
async fn no_slots_set_on_the_page_are_written_and_taken_and_begin_no_waiting_work() {
    let (router, _handle, dir) = serving();
    let router = &router;
    add_let_on(router, "First", 2).await;
    add_let_on(router, "Second", 4).await;
    assert_eq!(now(router, &[2, 4]).await, ["round", "waits"]);
    assert_eq!(
        set_slots(router, "trial", 0).await,
        (
            StatusCode::OK,
            json!({ "said": "projects.trial.slots = 0 instead of 1", "committed": false })
        )
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("install.toml")).unwrap(),
        FILE.replacen("slots = 1", "slots = 0", 1)
    );
    assert_eq!(engine(router, "trial").await, (json!(0), json!(1)));
    assert_eq!(now(router, &[2, 4]).await, ["round", "waits"]);
    assert_eq!(shown(router, "trial").await, (json!("0"), Value::Null));
}

// A project the file gives that the engine did not start with is put in force with the settings: its slots are the
// engine's from then on, and the page shows the engine running what the file gives. The projects the engine runs are as
// they were.
#[tokio::test(start_paused = true)]
async fn the_slots_of_a_project_the_engine_did_not_start_with_are_put_in_force_with_the_settings() {
    let (router, _handle, _dir) = serving();
    let router = &router;
    assert_eq!(set_slots(router, "fresh", 2).await.0, StatusCode::OK);
    assert_eq!(shown(router, "fresh").await, (json!("2"), Value::Null));
    assert_eq!(engine(router, "fresh").await, (json!(2), json!(0)));
    assert_eq!(engine(router, "trial").await, (json!(1), json!(0)));
}

// Where the loop cannot put what was written in force, the answer says it was written and is not in force, with why,
// and the page shows the engine still running what it ran with beside what the file now gives; saving again with nothing
// to change puts the file in force once the engine can take it. Fails where the answer says the change was made, or the
// file is put back, or a save of nothing does not put the file in force.
#[tokio::test(start_paused = true)]
async fn a_change_the_loop_cannot_take_is_answered_as_written_and_not_in_force_and_a_second_save_puts_it_in_force() {
    let (router, _handle, dir) = serving();
    let router = &router;
    let file = dir.path().join("install.toml");
    std::fs::write(&file, format!("{FILE}# unfit\n")).unwrap();
    let (status, answer) = set_slots(router, "trial", 3).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "the file was written, which the answer says: {answer}"
    );
    let said = answer["said"].as_str().unwrap().to_string();
    assert!(said.contains("projects.trial.slots = 3 instead of 1"), "{said}");
    let why = answer["notInForce"].as_str().unwrap().to_string();
    assert!(why.contains("the carriers cannot take them"), "{why}");
    assert!(
        std::fs::read_to_string(&file).unwrap().contains("slots = 3"),
        "the file keeps what was written"
    );
    assert_eq!(shown(router, "trial").await, (json!("3"), json!("1")));
    assert_eq!(engine(router, "trial").await, (json!(1), json!(0)));
    // The engine can take the file now: a save with nothing to change puts it in force.
    std::fs::write(&file, FILE.replacen("slots = 1", "slots = 3", 1)).unwrap();
    let (status, answer) = set_slots(router, "trial", 3).await;
    assert_eq!(
        (status, answer["said"].as_str()),
        (StatusCode::OK, Some("nothing changed"))
    );
    assert_eq!(shown(router, "trial").await, (json!("3"), Value::Null));
    assert_eq!(engine(router, "trial").await, (json!(3), json!(0)));
}

// A change that would take away what works that have not ended use is refused before it is written, with the refusal
// the judgment gives: here the works of the items of the project `other` that is left out of the file. Fails where the
// file is written, or the engine's slots change.
#[tokio::test(start_paused = true)]
async fn a_change_that_takes_away_what_unfinished_works_use_is_not_written() {
    let (router, _handle, dir) = serving();
    let router = &router;
    add_let_on(router, "First", 2).await;
    let file = dir.path().join("install.toml");
    let without_other = FILE.split("\n[projects.other]").next().unwrap().to_string();
    std::fs::write(&file, &without_other).unwrap();
    let (status, answer) = set_slots(router, "trial", 2).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("the settings no longer name the project other"),
        "{answer}"
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        without_other,
        "nothing was written"
    );
    assert_eq!(engine(router, "trial").await, (json!(1), json!(1)));
}

// The slots the owner sets on the page are the slots the System view counts the works against: over a span the most
// slots there were in it, of every project together, over a span that begins after the last change the number then,
// and the engine's record of them reaches back to when it started, so that neither says they were kept in part.
// Reference: the setting sequence below (one of each project at the start, three of `trial` a second after, one again a
// minute after), read as "the most the slots were set to while the span lasted" (the span's own definition in the
// owner's page: slots there were, most of them), the slots of every project added up at each time.
#[tokio::test(start_paused = true)]
async fn the_slots_set_on_the_page_are_the_slots_the_system_view_counts_the_works_against() {
    let (router, _handle, _dir) = serving();
    let router = &router;
    add_let_on(router, "First", 2).await;
    add_let_on(router, "Second", 4).await;
    crate::routes::pass(1_000).await;
    assert_eq!(set_slots(router, "trial", 3).await.0, StatusCode::OK);
    crate::routes::pass(60_000).await;
    assert_eq!(set_slots(router, "trial", 1).await.0, StatusCode::OK);
    crate::routes::pass(60_000).await;
    let over_all = get_json(router, "/api/v1/system").await;
    let occupancy = &over_all["waited"]["occupancy"];
    assert_eq!(
        occupancy["slots"], 4,
        "the most the slots were over the span: {occupancy}"
    );
    assert_eq!(
        occupancy["recorded"], true,
        "the engine kept the slots from its start: {occupancy}"
    );
    let after = START + 90_000;
    let later = get_json(router, &format!("/api/v1/system?weeks={after}")).await;
    let occupancy = &later["waited"]["occupancy"];
    assert_eq!(
        occupancy["slots"], 2,
        "a span that begins after the last change has the slots then: {occupancy}"
    );
    assert_eq!(occupancy["recorded"], true, "{occupancy}");
    let before = START - 1_000;
    let earlier = get_json(router, &format!("/api/v1/system?weeks={before}")).await;
    assert_eq!(
        earlier["waited"]["occupancy"]["recorded"], false,
        "a span that begins before the engine kept any says it did not keep them all through it: {earlier}"
    );
    assert_eq!(earlier["waited"]["occupancy"]["slots"], 4, "{earlier}");
}

// A restart asked on the page stops the engine as an install does, with the choice of the owner for the works going on
// kept with the stop, and the page's read of the engine says it; asked again with the other choice, the latest is the one
// that holds. Fails where the stop is not asked for, or the choice is not kept.
#[tokio::test(start_paused = true)]
async fn a_restart_asked_on_the_page_stops_the_engine_with_the_owners_choice_for_the_works() {
    let (router, _handle, _dir) = serving();
    let router = &router;
    // A round under way keeps the loop going while the stop waits for it.
    add_let_on(router, "First", 2).await;
    assert_eq!(get_json(router, "/api/v1/engine").await["stopping"], Value::Null);
    let (status, _) = post(router, "/api/v1/settings/restart", &json!({ "works": "GoOn" })).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let stopping = get_json(router, "/api/v1/engine").await["stopping"].clone();
    assert_eq!(
        (stopping["atOnce"].clone(), stopping["works"].clone()),
        (json!(false), json!("GoOn"))
    );
    let (status, _) = post(router, "/api/v1/settings/restart", &json!({ "works": "Held" })).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        get_json(router, "/api/v1/engine").await["stopping"]["works"],
        json!("Held")
    );
}

// A stop asked for as an act on the engine, which is what the command line and an install send, holds the works going
// on, whatever a restart from the page chose before it: the latest request's choice is the one kept. Fails where the
// act carries any other choice.
#[tokio::test(start_paused = true)]
async fn a_stop_asked_for_as_an_act_on_the_engine_holds_the_works_going_on() {
    let (router, _handle, _dir) = serving();
    let router = &router;
    // A round under way keeps the loop going while the stop waits for it.
    add_let_on(router, "First", 2).await;
    let (status, _) = post(router, "/api/v1/engine/acts", &json!({ "kind": "stop", "now": false })).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let stopping = get_json(router, "/api/v1/engine").await["stopping"].clone();
    assert_eq!(
        (stopping["atOnce"].clone(), stopping["works"].clone()),
        (json!(false), json!("Held"))
    );
    let (status, _) = post(router, "/api/v1/settings/restart", &json!({ "works": "GoOn" })).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        get_json(router, "/api/v1/engine").await["stopping"]["works"],
        json!("GoOn")
    );
    let (status, _) = post(router, "/api/v1/engine/acts", &json!({ "kind": "stop", "now": false })).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        get_json(router, "/api/v1/engine").await["stopping"]["works"],
        json!("Held")
    );
}

// A stop at once, as an act on the engine, ends the engine, so the choice is read from the store it kept it in once the
// engine has ended: it is `Held`. Fails where the act carries any other choice.
#[tokio::test(start_paused = true)]
async fn a_stop_at_once_asked_for_as_an_act_on_the_engine_is_kept_as_holding_the_works() {
    let (router, _handle, dir) = serving();
    let (status, _) = post(&router, "/api/v1/engine/acts", &json!({ "kind": "stop", "now": true })).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    // The engine's loop ends and lets go of the store.
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let kept = Store::open(dir.path().join("store.sqlite")).unwrap().stops().unwrap();
    assert_eq!(
        kept.iter().map(|stop| (stop.what, stop.works)).collect::<Vec<_>>(),
        [(store::StopAct::Now, store::OnRestart::Held)]
    );
}

// The engine is not stopped for a file it would not start with: the restart is refused saying why, and no stop is kept;
// a choice that is no choice of the works is refused too. Fails where the engine stops with such a file or on such a
// choice.
#[tokio::test(start_paused = true)]
async fn a_restart_is_refused_for_a_file_the_engine_would_not_start_with() {
    let (router, _handle, dir) = serving();
    let router = &router;
    std::fs::write(dir.path().join("install.toml"), format!("{FILE}# broken\n")).unwrap();
    let (status, answer) = post(router, "/api/v1/settings/restart", &json!({ "works": "GoOn" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(answer["error"].to_string().contains("the file is broken"), "{answer}");
    assert_eq!(get_json(router, "/api/v1/engine").await["stopping"], Value::Null);
    std::fs::write(dir.path().join("install.toml"), FILE).unwrap();
    let (status, _) = post(router, "/api/v1/settings/restart", &json!({ "works": "Never" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(get_json(router, "/api/v1/engine").await["stopping"], Value::Null);
}

// A restart on a file changed by hand is judged as a save of it is: where the file takes away what works that have not
// ended use (here the project `other`, whose works are under way), the restart is refused saying which and the engine is
// not stopped; where the hand edit takes nothing away, the engine stops. Fails where the restart stops the engine on the
// file that takes the project away, or where it is refused for a file that takes nothing away.
#[tokio::test(start_paused = true)]
async fn a_restart_on_a_file_changed_by_hand_is_refused_where_it_takes_away_what_unfinished_works_use() {
    let (router, _handle, dir) = serving();
    let router = &router;
    add_let_on(router, "First", 2).await;
    let file = dir.path().join("install.toml");
    std::fs::write(&file, FILE.split("\n[projects.other]").next().unwrap()).unwrap();
    let (status, answer) = post(router, "/api/v1/settings/restart", &json!({ "works": "GoOn" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
    let said = answer["error"].as_str().unwrap();
    assert!(said.contains("the settings no longer name the project other"), "{said}");
    assert!(said.contains("the engine is not stopped"), "{said}");
    assert_eq!(get_json(router, "/api/v1/engine").await["stopping"], Value::Null);
    std::fs::write(&file, FILE.replacen("slots = 1", "slots = 4", 1)).unwrap();
    let (status, answer) = post(router, "/api/v1/settings/restart", &json!({ "works": "GoOn" })).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    assert_ne!(get_json(router, "/api/v1/engine").await["stopping"], Value::Null);
}

// A restart that does not say, in one choice the engine knows, what the works going on do is taken as none: a body with
// no choice or a null one, a choice in other letters, a field the restart does not have beside the choice, and a body
// that is no object are each refused as unread, and no stop is kept. The reference is the stop's own words in the
// store: the choice is `Held` or `GoOn`. Fails where a body that is not a whole choice stops the engine.
#[tokio::test(start_paused = true)]
async fn a_restart_with_no_whole_choice_for_the_works_stops_nothing() {
    let (router, _handle, _dir) = serving();
    let router = &router;
    for body in [
        json!({}),
        json!({ "works": "goOn" }),
        json!({ "works": "GoOn", "now": true }),
        json!({ "works": null }),
        json!("GoOn"),
    ] {
        let (status, answer) = post(router, "/api/v1/settings/restart", &body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}: {answer}");
        assert_eq!(
            get_json(router, "/api/v1/engine").await["stopping"],
            Value::Null,
            "{body}"
        );
    }
}
