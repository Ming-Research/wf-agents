//! The works that ended, whose records the engine reads from its store only where one of them is named (decision
//! `an-ended-works-records-are-held-only-while-read`): what the pages keep of them is what their records give, no page
//! of many works reads the records of one, and a page of one whose records cannot be read says so.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::http::{Method, StatusCode};
use decide::run::Failure;
use serde_json::{Value, json};
use service::{Scripted, Views};
use store::{ItemNumber, Store, WorkNumber};
use web::items_cache::ItemsCache;
use work::Time;

use super::broken::{MissingWorkData, Refusing, Unreadable};
use super::look::{add, home, looking, opus};
use crate::routes::{
    Running, START, ask, get_json, levels, pass, post, project_slots, projects, running_with_pages, times, trial_dir,
    trial_flow, trial_has, trial_script, unscripted,
};

const S: u64 = 1000;

/// When the works of the store were begun: an hour before the engine under test starts.
const BEGAN: u64 = START - 3_600 * S;

/// The trial flow; `later`, a version of it with another title of its build, on which works that ended on the first
/// stay on a version that is no longer installed.
fn trial(later: bool) -> flow::Compiled {
    let mut source = trial_flow();
    if later {
        let build = source.cells.get_mut("build").expect("the trial flow builds");
        *build = build.replace("title = \"Build\"", "title = \"Build it\"");
    }
    flow::compile(&source, &trial_has(&flow::Source::default())).unwrap()
}

/// A flow of one cell, an act of the engine's, that ends its work as completed, with nothing to merge.
fn completion() -> flow::Compiled {
    let flow = r#"
        name = "completion"
        order = ["finish"]
        [limits]
        runs = 1
        returns = 1
        calls = 1
        leaves = 1
    "#;
    let act = flow::act_file("start");
    let parts = [
        (act.as_str(), "ends_work = \"completed\"\n"),
        (
            "../agents/waits.toml",
            include_str!("../../../../../flow/agents/waits.toml"),
        ),
        ("blocks/completed.toml", "shown = true\n"),
        (
            "blocks/start.toml",
            "from = \"start\"\nwrites = { text = \"The owner started the work.\" }\n",
        ),
    ];
    let finish = r#"
        title = "Complete"
        kind = "engine"
        act = "start"
        watches = ["start"]
        outputs = ["completed"]
    "#;
    let source = flow::Source {
        flow: flow.to_string(),
        files: test_support::texts(&parts),
        cells: test_support::texts(&[("finish", finish)]),
    };
    flow::compile(&source, &trial_has(&source)).unwrap()
}

/// A driver on the store at this path, which keeps what `pages` works out of each work that ended.
fn driver_on(path: &Path, flow: flow::Compiled, at: u64, pages: Option<driver::PageOf>) -> driver::Driver {
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        model: Box::new(|_, _, _| Some(opus().model)),
        new_session_at: Box::new(|_, _, _| None),
        changed: None,
        warm: Default::default(),
    };
    let (driver, _) = driver::Driver::open_with(
        Box::new(Store::open(path).unwrap()),
        vec![flow, completion(), repo_flows::home(), repo_flows::deliver()],
        project_slots(10),
        Some(policy),
        Time(at),
        driver::Launch::new("test", &["claude"]),
        pages,
    )
    .unwrap();
    driver
}

/// The works of the store and the time as they are played.
struct Play {
    driver: driver::Driver,
    clock: u64,
}

impl Play {
    fn now(&mut self) -> u64 {
        self.clock += 5 * S;
        self.clock
    }

    fn on(&mut self, work: WorkNumber, event: engine::Event) {
        let now = self.now();
        super::look::happened(&mut self.driver, now, work, event);
    }

    fn change(&mut self, item: ItemNumber, asked: driver::Asked) {
        let now = Time(self.now());
        (self.driver)
            .change(
                now,
                Some("The owner says why."),
                &work::Actor::Owner,
                vec![(item, asked)],
            )
            .expect("the change is made");
        self.let_go();
    }

    /// Answers each letting go of what a work held as it ended.
    fn let_go(&mut self) {
        for todo in self.driver.pending() {
            if matches!(todo.effect, engine::Effect::Release { .. }) {
                self.on(todo.work, engine::Event::Released);
            }
        }
    }

    /// The round of the work under way hands in what its cell writes, having cost something.
    fn round(&mut self, work: WorkNumber) {
        let (run, cell) = (self.driver.pending().into_iter())
            .find_map(|todo| match todo.effect {
                engine::Effect::Round { run, cell, .. } if todo.work == work => Some((run, cell.to_string())),
                _ => None,
            })
            .expect("a round is given");
        self.on(
            work,
            engine::Event::Ran {
                run,
                attempt: 1,
                on: opus(),
            },
        );
        let (block, content, value) = match cell.as_str() {
            "plan" => ("plan", "The plan.", None),
            "build" => ("code", "The code.", None),
            "review" => ("verdict", "It is right.", Some("yes".to_string())),
            "finish" => ("completed", "Nothing is to be merged.", None),
            _ => ("merged", "Merged as #31.", None),
        };
        let handed = engine::Handed {
            block: decide::BlockId(block.to_string()),
            content: content.to_string(),
            matters: true,
            value,
        };
        let spent = engine::Spent {
            took: engine::Took {
                usd_micros: 1_000 + self.clock % 997,
                uncached_tokens: 40,
                output_tokens: 7,
                ..engine::Took::NOTHING
            },
            ..engine::Spent::NOTHING
        };
        let came = engine::Came::hands_in(vec![handed]);
        self.on(work, engine::Event::Returned { run, came, spent });
    }

    /// The round of the work that is being stopped comes back, and the work lets go of what it held.
    fn stopped(&mut self, work: WorkNumber) {
        let run = (self.driver.pending().into_iter())
            .find_map(|todo| match todo.effect {
                engine::Effect::Stop { run } if todo.work == work => Some(run),
                _ => None,
            })
            .expect("a round is being stopped");
        let (came, spent) = (engine::Came::default(), engine::Spent::NOTHING);
        self.on(work, engine::Event::Returned { run, came, spent });
        self.let_go();
    }

    fn end(&self, work: WorkNumber) -> Option<decide::End> {
        self.driver.work_listed(work).expect("the work is listed").end
    }

    /// Adds an item that asks this and opens it.
    fn add(&mut self, title: &str, home: ItemNumber) -> (ItemNumber, WorkNumber) {
        let (item, work) = add(&mut self.driver, (title, "trial", "Please greet."), &[home], &[]);
        let now = Time(self.now());
        crate::routes::open_work(&mut self.driver, now, work);
        (item, work)
    }

    /// Takes the work through its four cells to its merge.
    fn merge(&mut self, work: WorkNumber) {
        for _ in 0..4 {
            self.round(work);
        }
        self.let_go();
        assert_eq!(self.end(work), Some(decide::End::Merged));
    }
}

/// The items of the store with their works: what each is, as [`played`] made them.
struct Works {
    /// Merged, on a version of its flow that is no longer installed.
    earlier: (ItemNumber, WorkNumber),
    /// Merged, followed, with a talk in which the architect asked a question that is still open.
    asked: (ItemNumber, WorkNumber),
    cancelled: (ItemNumber, WorkNumber),
    /// Ended as merged by a pull request outside the engine.
    outside: (ItemNumber, WorkNumber),
    completed: (ItemNumber, WorkNumber),
    going: (ItemNumber, WorkNumber),
}

impl Works {
    fn all(&self) -> [(ItemNumber, WorkNumber); 6] {
        [
            self.earlier,
            self.asked,
            self.cancelled,
            self.outside,
            self.completed,
            self.going,
        ]
    }
}

/// Keeps in the store at this path a work of every kind of end, and one that goes on.
fn played(path: &Path) -> Works {
    drop(crate::routes::with_account_in_use(Store::open(path).unwrap(), "claude"));
    let mut play = Play {
        driver: driver_on(path, trial(false), BEGAN, None),
        clock: BEGAN,
    };
    let home = home(&mut play.driver, "trial");
    let earlier = play.add("Greet early", home);
    play.merge(earlier.1);
    let clock = play.now();
    drop(play);
    let mut play = Play {
        driver: driver_on(path, trial(true), clock, None),
        clock,
    };
    let asked = play.add("Greet the asked", home);
    let pulled = engine::Event::Pulled {
        number: 31,
        url: "https://github.com/o/r/pull/31".to_string(),
    };
    play.on(asked.1, pulled);
    play.merge(asked.1);
    let question = json!({
        "version": 1,
        "ask": "Which greeting is next?",
        "options": [
            { "does": "Say hello", "follows": "Short." },
            { "does": "Say good morning", "follows": "Longer." }
        ],
        "recommends": 1,
        "why": "Short reads well."
    });
    let question = serde_json::from_value(question).expect("the question reads");
    for event in [
        engine::Event::Followed {
            added: false,
            why: Some("I want to watch it.".to_string()),
        },
        engine::Event::Talked {
            to: work::talk::Who::Architect,
            who: work::talk::Who::Owner,
            after: 0,
            text: "What greeting follows?".to_string(),
        },
        engine::Event::AskedInTalk { question },
    ] {
        play.on(asked.1, event);
    }
    let cancelled = play.add("Greet nobody", home);
    play.round(cancelled.1);
    play.change(cancelled.0, driver::Asked::Cancel);
    play.stopped(cancelled.1);
    let outside = play.add("Greet outside", home);
    play.change(outside.0, driver::Asked::MergedOutside(559));
    play.stopped(outside.1);
    let question = driver::NewItem {
        title: "Which greeting".to_string(),
        level: Some("2".to_string()),
        default_level: "2".to_string(),
        project: "trial".to_string(),
        flow: "completion".to_string(),
        under: vec![home],
        ..driver::NewItem::default()
    };
    let at = Time(play.now());
    let (item, work, _, _) = (play.driver)
        .add(at, question, &work::Actor::Owner)
        .expect("the item is added");
    let completed = (item, work);
    let at = Time(play.now());
    crate::routes::open_work(&mut play.driver, at, work);
    play.round(work);
    play.let_go();
    assert_eq!(play.end(work), Some(decide::End::Completed));
    // It is paused once its plan came back, so that no round of it is under way as the engine opens.
    let going = play.add("Greet on", home);
    let paused = engine::Event::Paused {
        by: decide::Pauser::Person,
        why: Some("Later.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    play.on(going.1, paused);
    play.round(going.1);
    let ends: Vec<Option<decide::End>> = [cancelled, outside, going].map(|(_, work)| play.end(work)).into();
    assert!(ends[0].is_some() && ends[1].is_some() && ends[2].is_none(), "{ends:?}");
    Works {
        earlier,
        asked,
        cancelled,
        outside,
        completed,
        going,
    }
}

/// A directory for a store, in memory where the system keeps files there, so that no write waits for the disk.
fn directory() -> tempfile::TempDir {
    let in_memory = Path::new("/dev/shm");
    let dir = match in_memory.is_dir() {
        true => tempfile::tempdir_in(in_memory),
        false => tempfile::tempdir(),
    };
    dir.unwrap()
}

/// A directory with a copy of the store at this path.
fn copy_of(path: &Path) -> tempfile::TempDir {
    let dir = directory();
    std::fs::copy(path, dir.path().join("store.sqlite")).unwrap();
    dir
}

/// The engine's loop on the store in this directory, with the pages over it.
fn served(
    dir: tempfile::TempDir,
    missing: Option<MissingWorkData>,
    pages: Option<driver::PageOf>,
) -> (Running, service::Handle) {
    served_by(trial_script(), dir, missing, pages)
}

/// [`served`], its rounds run by this script.
fn served_by(
    script: service::Script,
    dir: tempfile::TempDir,
    missing: Option<MissingWorkData>,
    pages: Option<driver::PageOf>,
) -> (Running, service::Handle) {
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let store: Box<dyn store::Storage + Send> = match missing {
        Some(missing) => Box::new(Unreadable { store, missing }),
        None => Box::new(store),
    };
    let carriers = Scripted::new(script).carriers(&projects());
    let kept = (levels(), web::items_cache::BOUND_MS);
    let (running, _, handle) = running_with_pages(store, dir, carriers, vec![trial(true), completion()], kept, pages);
    (running, handle)
}

/// The pages of many works.
const OF_MANY: [&str; 17] = [
    "/api/v1/items",
    "/api/v1/attention",
    "/api/v1/system",
    "/api/v1/system/charts",
    "/api/v1/system/under-way",
    "/api/v1/system/blocked",
    "/api/v1/system/works-spent?days=7",
    "/api/v1/plan/changes",
    "/api/v1/plan/search?text=greet",
    "/api/v1/plan/graph/1",
    "/api/v1/plan/layer/1",
    "/api/v1/plan/tags",
    "/api/v1/item-texts?project=trial",
    "/api/v1/pulls",
    "/api/v1/talks",
    "/api/v1/engine",
    "/api/v1/projects",
];

/// The pages of one work and its item, by the runs and halts a work of the trial flow may have.
fn of_one((item, work): (ItemNumber, WorkNumber)) -> Vec<String> {
    let mut paths: Vec<String> = ["", "/steps", "/did", "/record", "/usage", "/changes"]
        .map(|part| format!("/api/v1/works/{}{part}", work.0))
        .into();
    for block in ["request", "plan", "code", "verdict", "merged"] {
        paths.push(format!("/api/v1/works/{}/blocks/{block}/versions", work.0));
        paths.push(format!("/api/v1/works/{}/versions/{block}/1", work.0));
    }
    paths.push(format!("/api/v1/items/{}/conversation", item.0));
    paths.push(format!("/api/v1/plan/graph/{}", item.0));
    paths
}

/// The other pages of one work: a halt, and those that read its records before they ask a carrier.
const ASKED_FURTHER: [&str; 8] = [
    "/halts/1",
    "/changes",
    "/changes/diff?path=greeting",
    "/runs/1/rounds/1/told",
    "/runs/1/rounds/1/doing",
    "/runs/1/rounds/1/doing/stream",
    "/runs/1/forks",
    "/lines/engineer/sessions/1/system",
];

/// The answer to a read, without the name of the process that a cursor holds.
async fn answer(router: &Router, path: &str) -> (StatusCode, Value) {
    let (status, _, body) = ask(router, Method::GET, path).await;
    let mut body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if let Some(body) = body.as_object_mut() {
        body.remove("cursor");
    }
    (status, body)
}

/// The runs of the work, as its page's steps name them.
async fn runs_of(router: &Router, work: WorkNumber) -> Vec<u64> {
    let page = get_json(router, &format!("/api/v1/works/{}", work.0)).await;
    let steps = page["steps"].as_array().expect("the page has steps");
    (steps.iter())
        .filter(|step| step["kind"] == "run")
        .filter_map(|step| step["run"].as_u64())
        .collect()
}

// Every page of a store of works that ended in each way is the same where the engine keeps what the pages read of them
// as where each read works it out of the works' records: the lists, the System view and its charts, the search, and of
// each work its page, steps, usage, record, versions, runs, rounds and talk. Fails where what is kept leaves out or
// changes something, as the wait of an open question, the pull request of a merge outside or the title of a cell of a
// version no longer installed.
#[tokio::test(start_paused = true)]
async fn every_page_is_the_same_from_what_is_kept_of_the_ended_works_and_from_their_records() {
    let dir = directory();
    let path = dir.path().join("store.sqlite");
    let works = played(&path);
    let (from_records, _) = served(copy_of(&path), None, None);
    let (kept, _) = served(copy_of(&path), None, Some(web::pages()));
    let mut paths: Vec<String> = OF_MANY.map(str::to_string).into();
    for (item, work) in works.all() {
        paths.extend(of_one((item, work)));
        let runs = runs_of(&kept.router, work).await;
        assert!(!runs.is_empty(), "{work} has no run");
        for run in runs {
            paths.push(format!("/api/v1/works/{}/runs/{run}", work.0));
            paths.push(format!("/api/v1/works/{}/runs/{run}/rounds/1", work.0));
        }
    }
    for path in &paths {
        let expected = answer(&from_records.router, path).await;
        assert_eq!(answer(&kept.router, path).await, expected, "{path}");
    }
    for path in OF_MANY {
        assert_eq!(answer(&kept.router, path).await.0, StatusCode::OK, "{path}");
    }
    // What is compared holds what each work is there for.
    let items = get_json(&kept.router, "/api/v1/items").await;
    let of = |(item, _): (ItemNumber, WorkNumber)| {
        let items = items["items"].as_array().expect("the items are given");
        (items.iter())
            .find(|given| given["number"] == item.0)
            .expect("the item is given")
            .clone()
    };
    assert_eq!(of(works.earlier)["work"]["now"]["kind"], "merged");
    assert_eq!(of(works.asked)["work"]["waits"].as_array().map(Vec::len), Some(1));
    assert_eq!(of(works.cancelled)["work"]["now"]["kind"], "cancelled");
    assert_eq!(of(works.completed)["work"]["now"]["kind"], "completed");
    assert_ne!(of(works.outside)["work"]["now"], of(works.going)["work"]["now"]);
}

// No page of many works, from the first the engine is asked for, and no view of the architect's of them, reads the
// records of a work that ended: each work is read once, as the engine opens, and one that ends later is kept the same
// way. Fails where a list, the System view or a search asks for the records of the works it goes over.
#[tokio::test(start_paused = true)]
async fn no_page_of_many_works_reads_the_records_of_an_ended_one() {
    let dir = directory();
    let path = dir.path().join("store.sqlite");
    let works = played(&path);
    let counted = Arc::new(Refusing {
        work: works.asked.1,
        refuses: AtomicBool::new(false),
        loads: AtomicUsize::new(0),
    });
    let missing = MissingWorkData::Refused(counted.clone());
    let (running, handle) = served(copy_of(&path), Some(missing), Some(web::pages()));
    let loads = || counted.loads.load(Ordering::Relaxed);
    for path in OF_MANY {
        assert_eq!(answer(&running.router, path).await.0, StatusCode::OK, "{path}");
        // The root and the six items each have a work.
        assert_eq!(loads(), 7, "{path} read the records of a work");
    }
    // One work named is read, and once.
    for _ in 0..2 {
        get_json(&running.router, &format!("/api/v1/works/{}", works.asked.1.0)).await;
    }
    assert_eq!(loads(), 8);
    // A work that ends while the engine runs is kept as those that ended before, once the engine took what ended it.
    let going = works.going.1;
    let is_kept = move |driver: &driver::Driver| driver.page(going).is_some();
    assert!(!handle.read(is_kept).await.expect("the engine runs"));
    let act = format!("/api/v1/works/{}/acts", going.0);
    let (status, said) = post(&running.router, &act, &json!({ "kind": "cancel", "why": "Not now." })).await;
    assert!(status.is_success(), "{said}");
    pass(60_000).await;
    assert!(handle.read(is_kept).await.expect("the engine runs"));
    get_json(&running.router, "/api/v1/items").await;
    assert_eq!(loads(), 8, "the engine read a work again as it ended");
    // The architect's views, over the driver itself.
    let copied = copy_of(&path);
    let from_records = driver_on(&copied.path().join("store.sqlite"), trial(true), START, None);
    let driver = driver_on(&path, trial(true), START, Some(web::pages()));
    let before = driver.works_loaded();
    for view in [
        r#"[{"search": "greet", "ended": true}]"#,
        r#"[{"recent": 7}]"#,
        r#"[{"items": 0}]"#,
        r#"[{"layer": 0}]"#,
        r#"[{"order": 0}]"#,
        r#"[{"owner": 0}]"#,
    ] {
        let say = |driver: &driver::Driver| {
            let asking = (WorkNumber(1), Some("trial"));
            looking(|_| {}).look(driver, Time(START + 60 * S), asking, view, None)
        };
        let said = say(&driver);
        assert_eq!(
            driver.works_loaded(),
            before,
            "{view} read the records of a work: {said}"
        );
        assert_eq!(said, say(&from_records), "{view}");
    }
}

/// The levels of the pages, an item that names none being at this one.
fn levels_from(default: &str) -> service::Levels {
    let levels = [("1", "Easy work"), ("2", "Ordinary work"), ("3", "Hard work")].map(|(name, desc)| service::Level {
        name: name.to_string(),
        desc: desc.to_string(),
    });
    service::Levels::new(levels, default, Some("2"), Some("2")).expect("the levels are made")
}

/// The pages over this loop, their items read at the levels held here as they stand at each read, with their cache.
fn at_levels(handle: &service::Handle, held: &Arc<Mutex<service::Levels>>) -> (Router, Arc<ItemsCache>) {
    let held = held.clone();
    let now = move || Arc::new(held.lock().expect("the levels are held").clone());
    let cache = Arc::new(ItemsCache::live(handle.clone(), now));
    let flows = web::Flows::dirs(trial_dir().join("flow"), Box::new(trial_has));
    let read = (
        web::talks::Talks::none(),
        web::overseer_messages::OverseerMessages::none(),
    );
    let router = web::with_works_over(
        flows,
        cache.clone(),
        handle.clone(),
        levels(),
        projects(),
        times(),
        read,
    );
    (router, cache)
}

// The list of items, once a round that could not run holds the agents' rounds of every work, once the levels changed
// and once the architects answer, is worked out again with no work that ended read from the store, and gives of each
// what one worked out of the works' records gives. Fails where such a change has the records of the ended works read,
// or leaves in the list what stood before it.
#[tokio::test(start_paused = true)]
async fn a_change_of_the_shared_wait_the_levels_or_the_switch_reads_no_ended_work_for_the_items() {
    let dir = directory();
    let path = dir.path().join("store.sqlite");
    let works = played(&path);
    let counted = Arc::new(Refusing {
        work: works.asked.1,
        refuses: AtomicBool::new(false),
        loads: AtomicUsize::new(0),
    });
    let missing = MissingWorkData::Refused(counted.clone());
    // The build of the work that goes on fails for a cause every work shares, which no check of the outside is taken of
    // for half a minute.
    let mut script = trial_script();
    let rounds = &mut script.flows.get_mut("trial").expect("the trial is scripted").rounds;
    let build = (rounds.iter_mut().find(|round| round.cell == "build")).expect("the build is scripted");
    unscripted(build);
    build.took = Default::default();
    build.fails = Some("no account is in use".to_string());
    build.failure = Some(Failure::CannotRun);
    let (kept, kept_handle) = served_by(script.clone(), copy_of(&path), Some(missing), Some(web::pages()));
    let (records, records_handle) = served_by(script, copy_of(&path), None, None);
    let held = Arc::new(Mutex::new(levels_from("2")));
    let (pages, cache) = at_levels(&kept_handle, &held);
    let (from_records, _) = at_levels(&records_handle, &held);
    let going = works.going.0.0;
    // The items of the works that ended, the same from both, with whether a shared wait stands.
    let read = async |what: &str| {
        let built = cache.built();
        let [mut said, expected] = [
            get_json(&pages, "/api/v1/items").await,
            get_json(&from_records, "/api/v1/items").await,
        ];
        assert!(cache.built() > built, "{what}: nothing was worked out again");
        assert_eq!(
            counted.loads.load(Ordering::Relaxed),
            7,
            "{what}: a work was read again"
        );
        let ended = |items: &Value| -> Vec<Value> {
            let items = items["items"].as_array().expect("the items are given");
            items.iter().filter(|item| item["number"] != going).cloned().collect()
        };
        assert_eq!(ended(&said), ended(&expected), "{what}");
        (ended(&said), said["outage"].take())
    };
    let (first, outage) = read("at first").await;
    assert_eq!((first.len(), outage), (6, Value::Null));
    // Opened, the work that goes on is let on.
    for router in [&kept.router, &records.router] {
        let open = json!({ "kind": "open", "item": going });
        let (status, said) = post(router, "/api/v1/engine/acts", &open).await;
        assert!(status.is_success(), "{said}");
    }
    pass(3 * S).await;
    let (_, outage) = read("with a shared wait").await;
    assert_eq!(outage["failure"], "cannotRun");
    *held.lock().expect("the levels are held") = levels_from("1");
    read("at other levels").await;
    for handle in [&kept_handle, &records_handle] {
        handle.set_architect_answers(true).await.expect("the switch is set");
    }
    read("as the architects answer").await;
}

// A work that ended and that the store gives no more is said to be unreadable, with the store's reason, by each page
// and each act that names it, and is not shown as a work of which nothing is known to have happened; the lists and the
// other works are as they were, and the work is read again once the store gives it. Fails where such a page is empty or
// says there is no such work, or where the engine stops.
#[tokio::test(start_paused = true)]
async fn a_page_of_an_ended_work_the_store_gives_no_more_says_so_and_every_other_page_is_as_it_was() {
    let dir = directory();
    let path = dir.path().join("store.sqlite");
    let works = played(&path);
    let (item, work) = works.asked;
    let refusing = Arc::new(Refusing {
        work,
        refuses: AtomicBool::new(false),
        loads: AtomicUsize::new(0),
    });
    let missing = MissingWorkData::Refused(refusing.clone());
    let (running, handle) = served(copy_of(&path), Some(missing), Some(web::pages()));
    let router = &running.router;
    let mut others: Vec<String> = OF_MANY.map(str::to_string).into();
    others.extend(of_one(works.cancelled));
    let mut before = Vec::new();
    for path in &others {
        before.push(answer(router, path).await);
    }
    refusing.refuses.store(true, Ordering::Relaxed);
    let sibling = works.going.0;
    let recipients = serde_json::json!([
        {"item": item.0, "part": "recipients"},
        {"item": sibling.0, "part": "recipients"}
    ])
    .to_string();
    let result = handle
        .read(move |driver| super::look::look(driver, &looking(|_| {}), START, "trial", &recipients))
        .await
        .unwrap();
    let views: Vec<_> = result.split("\n## ").skip(1).collect();
    assert_eq!(views.len(), 2, "{result}");
    assert!(views[0].contains("the disk gives no more of it"), "{result}");
    assert!(views[1].contains("Available recipients: owner"), "{result}");
    let named: Vec<String> = (["", "/steps", "/did", "/record", "/usage", "/runs/1", "/runs/1/rounds/1"].iter())
        .map(|part| format!("/api/v1/works/{}{part}", work.0))
        .chain(["plan", "merged"].map(|block| format!("/api/v1/works/{}/blocks/{block}/versions", work.0)))
        .chain([format!("/api/v1/works/{}/versions/plan/1", work.0)])
        .chain(ASKED_FURTHER.map(|part| format!("/api/v1/works/{}{part}", work.0)))
        .chain([format!("/api/v1/items/{}/conversation", item.0)])
        .collect();
    let reason = [format!("W{}", work.0), "the disk gives no more of it".to_string()];
    let says_so = |(status, body): &(StatusCode, Value)| {
        // default: an answer with no error says nothing of why, which is what is looked for.
        let error = body["error"].as_str().unwrap_or_default();
        *status == StatusCode::INTERNAL_SERVER_ERROR && reason.iter().all(|word| error.contains(word))
    };
    let mut answers = Vec::new();
    for path in &named {
        answers.push((path.clone(), answer(router, path).await));
    }
    let cleared = json!({ "kind": "unfollow", "why": "It is done." });
    let act = format!("/api/v1/works/{}/acts", work.0);
    let refused = post(router, &act, &cleared).await;
    answers.push((act, refused));
    // All together, so that one run shows each that says something else.
    answers.retain(|(_, answer)| !says_so(answer));
    assert!(answers.is_empty(), "{answers:#?}");
    for (path, before) in others.iter().zip(&before) {
        assert_eq!(&answer(router, path).await, before, "{path}");
    }
    // The store gives it again.
    refusing.refuses.store(false, Ordering::Relaxed);
    for path in &named[..5] {
        assert_eq!(answer(router, path).await.0, StatusCode::OK, "{path}");
    }
    let conversation = get_json(router, &format!("/api/v1/items/{}/conversation", item.0)).await;
    assert!(
        conversation.to_string().contains("What greeting follows?"),
        "{conversation}"
    );
}
