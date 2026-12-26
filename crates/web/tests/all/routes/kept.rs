//! `GET /api/v1/items` as the items are kept between reads: an item nothing happened to is not worked out again, a page
//! that gives the cursor it was last given is given only what changed since, what git says of a work is looked at off
//! the read and told when it ended, and what is kept is what a whole working out gives.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use decide::run::Failure;
use serde_json::{Value, json};
use service::{Along, Diffstat, OfWork, Round, RoundReply, Rounds, Scripted, Seen};
use store::Store;
use tower::ServiceExt;
use web::items_cache::{BOUND_MS, ItemsCache};

use crate::routes::{
    Running, add_item, edit, get_json, greeted, levels, next, pass, post, projects, rooted, running_kept, trial_flow,
    trial_script, unscripted,
};

/// The CI run a round is said to stand as, where the test has it said.
const RUN: &str = "https://ci.example/runs/7";

/// The trial's agents, each round of which is said to stand as a CI run this many milliseconds after it began, which no
/// record of the work tells.
struct Linking {
    agents: Arc<dyn Rounds>,
    after: u64,
}

impl Rounds for Linking {
    fn give(&self, round: Round, reply: RoundReply) {
        let saying = reply.saying(round.number);
        let after = self.after;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(after)).await;
            saying.say(Some(Along::Runs {
                at: RUN.to_string(),
                queued_for: None,
            }));
        });
        self.agents.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.agents.stop(round, reply);
    }
}

/// The trial's acts, whose repository says each work changed one file and as many lines as the test says, as the
/// test lets it: a look that takes this many milliseconds, waits until it is let end, or fails; and how many looks were
/// asked of it.
struct Looking {
    acts: Arc<dyn Rounds>,
    asked: AtomicUsize,
    delay: AtomicU64,
    lines: AtomicU64,
    waits: AtomicBool,
    fails: AtomicBool,
    panics: AtomicBool,
    let_end: tokio::sync::Semaphore,
}

impl Rounds for Looking {
    fn give(&self, round: Round, reply: RoundReply) {
        self.acts.give(round, reply);
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        self.acts.stop(round, reply);
    }

    fn seen(&self, _: OfWork) -> Pin<Box<dyn Future<Output = Result<Seen, String>> + Send + '_>> {
        Box::pin(async move {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if self.panics.load(Ordering::SeqCst) {
                panic!("the carrier broke");
            }
            tokio::time::sleep(Duration::from_millis(self.delay.load(Ordering::SeqCst))).await;
            if self.waits.load(Ordering::SeqCst) {
                self.let_end.acquire().await.expect("the semaphore is open").forget();
            }
            if self.fails.load(Ordering::SeqCst) {
                return Err("git is not there".to_string());
            }
            Ok(Seen {
                changed: Some(Diffstat {
                    files: 1,
                    added: self.lines.load(Ordering::SeqCst),
                    removed: 0,
                }),
                pull: None,
            })
        })
    }
}

impl Looking {
    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

/// The trial flow run with this script, its acts' repository as [`Looking`] says it, its items kept this long where
/// something is under way.
fn kept(script: service::Script, bound: u64) -> (Running, Arc<ItemsCache>, service::Handle, Arc<Looking>) {
    kept_on(script, bound, None, &trial_flow())
}

/// [`kept`] on this flow, with each round of its agents said to run as a CI run this many milliseconds after it began,
/// where that is given.
fn kept_on(
    script: service::Script,
    bound: u64,
    link_after: Option<u64>,
    flow: &flow::Source,
) -> (Running, Arc<ItemsCache>, service::Handle, Arc<Looking>) {
    // Slots enough that one work's round takes none that another waits for, unless the script sets them.
    let mut script = script;
    script.slots = script.slots.or(Some(8));
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut carriers = Scripted::new(script).carriers(&crate::routes::projects());
    let looking = Arc::new(Looking {
        acts: carriers.acts.clone(),
        asked: AtomicUsize::new(0),
        delay: AtomicU64::new(0),
        lines: AtomicU64::new(3),
        waits: AtomicBool::new(false),
        fails: AtomicBool::new(false),
        panics: AtomicBool::new(false),
        let_end: tokio::sync::Semaphore::new(0),
    });
    carriers.acts = looking.clone();
    if let Some(after) = link_after {
        carriers.agents = Arc::new(Linking {
            agents: carriers.agents.clone(),
            after,
        });
    }
    let (running, cache, handle) = running_kept(Box::new(store), dir, carriers, flow, levels(), bound);
    (running, cache, handle, looking)
}

/// An item of the trial flow, added held. Added with [`add_item`], it stands under a home of its own, which has the
/// number before it: the first item is #2, the second #4, and so on.
fn item(title: &str, on: Value, project: &str) -> Value {
    json!({
        "title": title,
        "dependsOn": on,
        "project": project,
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Please.", "value": null }],
    })
}

/// The items read, as the page reads them: with this cursor, or with none.
async fn read(router: &Router, since: Option<&str>) -> Value {
    match since {
        Some(since) => get_json(router, &format!("/api/v1/items?since={since}")).await,
        None => get_json(router, "/api/v1/items").await,
    }
}

/// The numbers of the items a read gives.
fn numbers(read: &Value) -> Vec<u64> {
    (read["items"].as_array().unwrap())
        .iter()
        .map(|item| item["number"].as_u64().unwrap())
        .collect()
}

fn cursor(read: &Value) -> String {
    read["cursor"].as_str().unwrap().to_string()
}

const GO_ON: &str = r#"{ "kind": "goOn", "halt": 2 }"#;

// A page reads everything once and then what changed; an item nothing happened to is not worked out again, and its
// work, which the act on another did not touch, is not given again.
#[tokio::test(start_paused = true)]
async fn an_item_nothing_happened_to_is_not_worked_out_again_and_not_given_again() {
    let (running, cache, _, _) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    greeted(router).await;
    assert_eq!(
        add_item(router, &item("Second", json!([]), "trial")).await.0,
        StatusCode::OK
    );
    let first = read(router, None).await;
    assert_eq!(
        (first["full"].clone(), numbers(&first)),
        (json!(true), vec![1, 2, 3, 4])
    );
    let built = cache.built();
    assert_eq!(
        built, 5,
        "each item was worked out once, the root a second time, as the second home came under it"
    );

    pass(2000).await;
    let quiet = read(router, Some(&cursor(&first))).await;
    assert_eq!((quiet["full"].clone(), numbers(&quiet)), (json!(false), vec![]));
    assert_eq!(cursor(&quiet), cursor(&first));
    assert_eq!(cache.built(), built, "nothing was worked out again");

    // The owner lets the first work go on: it begins a round, which the second does not.
    let act: Value = serde_json::from_str(GO_ON).unwrap();
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &act).await.0,
        StatusCode::NO_CONTENT
    );
    let moved = read(router, Some(&cursor(&first))).await;
    assert_eq!(numbers(&moved), vec![2]);
    assert_eq!(
        cache.built(),
        built + 1,
        "only the work that moved was worked out again"
    );
    assert_ne!(cursor(&moved), cursor(&first));
}

// A cursor that is of another process, or that cannot be read, or is ahead of the items, gives every item and says so.
#[tokio::test(start_paused = true)]
async fn a_cursor_of_another_process_or_unreadable_gives_every_item_and_says_so() {
    let (running, _, _, _) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    greeted(router).await;
    let first = read(router, None).await;
    let own = cursor(&first);
    let (boot, _) = own.split_once('.').unwrap();
    for since in [
        "garbage".to_string(),
        "ffff.1".to_string(),
        "x.y".to_string(),
        format!("{boot}.y"),
        format!("{boot}."),
        String::new(),
        format!("{boot}.999999"),
    ] {
        let read = read(router, Some(&since)).await;
        assert_eq!(
            (read["full"].clone(), numbers(&read)),
            (json!(true), vec![1, 2]),
            "{since:?}"
        );
    }
    let own_again = read(router, Some(&own)).await;
    assert_eq!((own_again["full"].clone(), numbers(&own_again)), (json!(false), vec![]));
}

// What whoever plans the work changes of an item reaches the page as that item alone, and as each other item whose
// main dependency the change moved.
#[tokio::test(start_paused = true)]
async fn a_change_to_one_item_reaches_the_page_and_no_other_item_is_given() {
    let (running, cache, _, _) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    // The second depends on the first, which stands under its home as well, the root of the project being #1: the first is
    // #3, the second #5 and the third #7.
    rooted(router, "trial").await;
    for (title, on) in [("First", json!([])), ("Second", json!([3])), ("Third", json!([]))] {
        assert_eq!(add_item(router, &item(title, on, "trial")).await.0, StatusCode::OK);
    }
    let first = read(router, None).await;
    let built = cache.built();
    let asked = json!({
        "why": "The third waits for the first",
        "changes": [
            { "kind": "title", "item": 7, "title": "Third, narrowed" },
            { "kind": "dependsOn", "item": 7, "on": 3 },
        ],
    });
    assert_eq!(
        post(router, "/api/v1/items/changes", &asked).await,
        (StatusCode::OK, json!({ "changed": [true, true] }))
    );
    let moved = read(router, Some(&cursor(&first))).await;
    assert_eq!(numbers(&moved), vec![7]);
    assert_eq!(moved["items"][0]["title"], "Third, narrowed");
    assert_eq!(moved["items"][0]["dependsOn"], json!([3]));
    assert_eq!(cache.built(), built + 1);
    // The third's dependency made the main one, the first stands under the third and not its home: the first is given;
    // the third is as the page has it, the change kept in its record, which the list of items does not carry.
    let main = json!({
        "why": "The first stands under the third",
        "changes": [{ "kind": "main", "item": 7, "on": 3 }],
    });
    // The first's main dependency moved with it, which the answer says.
    assert_eq!(
        post(router, "/api/v1/items/changes", &main).await,
        (
            StatusCode::OK,
            json!({ "changed": [true], "warnings": ["#3 is now drawn under #7, not under #2."] })
        )
    );
    let mained = read(router, Some(&cursor(&moved))).await;
    assert_eq!(numbers(&mained), vec![3]);
    assert_eq!(mained["items"][0]["mainDependent"], json!(7));
    assert_eq!(cache.built(), built + 3);
}

// The items a page holds, a whole read and then what each read gave since, are what a working out of every item gives,
// which a cache of its own does as it reads them from nothing: after each step of a history that takes in what every
// summary is made from.
struct Page {
    items: BTreeMap<u64, Value>,
    cursor: Option<String>,
}

/// The items a page holds that are no home: the homes the items stand under are never opened.
fn tested(page: &Page) -> impl Iterator<Item = &Value> {
    page.items.values().filter(|item| item["title"] != "Home")
}

impl Page {
    async fn read(&mut self, router: &Router) {
        let read = read(router, self.cursor.as_deref()).await;
        if read["full"] == json!(true) {
            self.items.clear();
        }
        for item in read["items"].as_array().unwrap() {
            self.items.insert(item["number"].as_u64().unwrap(), item.clone());
        }
        self.cursor = Some(cursor(&read));
    }

    /// Reads and says whether what the page holds is what a cache that has nothing gives. A work that has not ended has
    /// its time counted to the time it is worked out, and an item no page asked the bar of is not worked out again as
    /// the clock moves (the selected bar is: `a_cursor_read_refreshes_only_the_named_waiting_bar_and_carries_other_changes`),
    /// so the time bar of such a work is left out: the page's was worked out earlier than the working out it is held
    /// against, and the two differ in that time alone.
    async fn is_whole(&mut self, router: &Router, handle: &service::Handle, at: &str) {
        self.read(router).await;
        let whole = web::interface::router(
            handle.clone(),
            levels(),
            projects(),
            crate::routes::times(),
            (
                web::talks::Talks::none(),
                web::overseer_messages::OverseerMessages::none(),
            ),
        );
        // A read starts the looks that are due and waits for none: the first read of a cache that has nothing starts
        // every look. Once they ended, the page and that cache are read at one time: the second pass lets what a round
        // does at the instant the first ends at reach the loop before either read, not between the two.
        read(&whole, None).await;
        pass(50).await;
        pass(1).await;
        self.read(router).await;
        let from_nothing = read(&whole, None).await;
        let mut wholly: BTreeMap<u64, Value> = BTreeMap::new();
        for item in from_nothing["items"].as_array().unwrap() {
            wholly.insert(item["number"].as_u64().unwrap(), item.clone());
        }
        let unbarred = |items: &BTreeMap<u64, Value>| -> BTreeMap<u64, Value> {
            items
                .iter()
                .map(|(number, item)| {
                    let mut item = item.clone();
                    let ended = item["work"]["state"] == "merged" || item["work"]["state"] == "cancelled";
                    if !ended {
                        item["work"]["bar"] = Value::Null;
                    }
                    (*number, item)
                })
                .collect()
        };
        assert_eq!(unbarred(&self.items), unbarred(&wholly), "{at}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_items_a_page_holds_are_what_a_working_out_of_every_item_gives_after_each_step() {
    let (running, _, handle, _) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    let mut page = Page {
        items: BTreeMap::new(),
        cursor: None,
    };
    rooted(router, "trial").await;
    for (title, on, project) in [
        ("First", json!([]), "trial"),
        ("Second", json!([3]), "trial"),
        ("Third", json!([]), "other"),
    ] {
        assert_eq!(add_item(router, &item(title, on, project)).await.0, StatusCode::OK);
    }
    page.is_whole(router, &handle, "the items added").await;

    // A work whose item is opened begins a round.
    let open = json!({ "kind": "open", "item": 3 });
    assert_eq!(post(router, "/api/v1/engine/acts", &open).await.0, StatusCode::OK);
    pass(500).await;
    page.is_whole(router, &handle, "a round under way").await;
    assert_eq!(page.items[&3]["work"]["now"]["kind"], "round");

    // Its run goes round to its limit, and the work waits for the owner.
    pass(6000).await;
    page.is_whole(router, &handle, "a work waiting for the owner").await;
    assert_eq!(page.items[&3]["work"]["now"]["kind"], "waits");

    // Closing every item stops every work after its round, and opening the first item again lets it on.
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "close" })).await.0,
        StatusCode::NO_CONTENT
    );
    page.is_whole(router, &handle, "every item closed").await;
    assert_eq!(post(router, "/api/v1/engine/acts", &open).await.0, StatusCode::OK);
    page.is_whole(router, &handle, "the first item opened again").await;

    // An item is retitled.
    let asked = json!({
        "why": "Say what it is",
        "changes": [{ "kind": "title", "item": 7, "title": "Third, narrowed" }],
    });
    assert_eq!(post(router, "/api/v1/items/changes", &asked).await.0, StatusCode::OK);
    page.is_whole(router, &handle, "an item retitled").await;
    assert_eq!(page.items[&7]["title"], "Third, narrowed");

    // The owner lets the first work go on to its merge, and the second, which waited for it, would run by its end but
    // that its item was never opened.
    let go_on: Value = serde_json::from_str(GO_ON).unwrap();
    assert_eq!(
        post(router, "/api/v1/works/3/acts", &go_on).await.0,
        StatusCode::NO_CONTENT
    );
    for step in 0..240 {
        pass(250).await;
        page.is_whole(router, &handle, &format!("step {step} to the merge"))
            .await;
        if page.items[&3]["work"]["now"]["kind"] == "merged" {
            break;
        }
    }
    assert_eq!(page.items[&3]["work"]["now"]["kind"], "merged");
    assert_eq!(page.items[&5]["work"]["now"]["kind"], "outOfScope");
    page.is_whole(router, &handle, "the merge").await;
}

// What holds every work at once changes with no record of any work: the agents' command line cannot run, and the engine's
// check finds it well again. The items a page holds are what a working out of every item gives all the while.
#[tokio::test(start_paused = true)]
async fn the_items_a_page_holds_are_what_a_working_out_of_every_item_gives_while_the_agents_wait_comes_and_goes() {
    let mut script = trial_script();
    let plan = script.flows.get_mut("trial").unwrap();
    let mut failing = plan.rounds[0].clone();
    failing.round = 4;
    unscripted(&mut failing);
    failing.took = Default::default();
    failing.fails = Some("no account is in use".to_string());
    failing.failure = Some(Failure::CannotRun);
    plan.rounds.push(failing);
    let (running, _, handle, _) = kept(script, BOUND_MS);
    let router = &running.router;
    let mut page = Page {
        items: BTreeMap::new(),
        cursor: None,
    };
    greeted(router).await;
    assert_eq!(
        add_item(router, &item("Second", json!([]), "trial")).await.0,
        StatusCode::OK
    );
    page.is_whole(router, &handle, "a work waiting for the owner").await;
    let waits_for_agents = |page: &Page, number: u64| {
        (page.items[&number]["work"]["waits"].as_array().unwrap())
            .iter()
            .any(|wait| wait["key"] == "agents")
    };
    assert!(!waits_for_agents(&page, 2));

    let go_on: Value = serde_json::from_str(GO_ON).unwrap();
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &go_on).await.0,
        StatusCode::NO_CONTENT
    );
    // Within the half minute before the engine's first check of the outside, the wait holds, and every work is told it.
    pass(5000).await;
    page.is_whole(router, &handle, "the agents' command line cannot run")
        .await;
    assert!(waits_for_agents(&page, 2));

    // The check finds it well: the wait no longer holds, with no record of either work.
    pass(40_000).await;
    page.is_whole(router, &handle, "the wait no longer holds").await;
    assert!(!waits_for_agents(&page, 2));
}

// A round said to stand as a CI run, after it began: no record of the work tells it, and its summary says where it runs.
#[tokio::test(start_paused = true)]
async fn the_items_a_page_holds_are_what_a_working_out_of_every_item_gives_when_a_round_is_said_to_run_as_a_ci_run() {
    let script = trial_script_text().replacen("ms = 1500", "ms = 600000", 1);
    let (running, _, handle, _) = kept_on(
        service::Script::read(&script).unwrap(),
        BOUND_MS,
        Some(2000),
        &trial_flow(),
    );
    let router = &running.router;
    let mut page = Page {
        items: BTreeMap::new(),
        cursor: None,
    };
    assert_eq!(
        add_item(router, &item("First", json!([]), "trial")).await.0,
        StatusCode::OK
    );
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 }))
            .await
            .0,
        StatusCode::OK
    );
    pass(1000).await;
    page.is_whole(router, &handle, "a round under way, not said to run as a CI run")
        .await;
    assert_eq!(page.items[&2]["work"]["now"]["kind"], "round");
    assert_eq!(page.items[&2]["work"]["now"]["at"], Value::Null);

    pass(2000).await;
    page.is_whole(router, &handle, "the round said to run as a CI run")
        .await;
    assert_eq!(page.items[&2]["work"]["now"]["at"], RUN);
}

// What holds every work at once changes what each says it waits for though no record of it grew: the engine is asked to
// stop while a work waits for a slot.
#[tokio::test(start_paused = true)]
async fn the_items_a_page_holds_are_what_a_working_out_of_every_item_gives_when_the_engine_is_asked_to_stop() {
    let script = trial_script_text().replacen("ms = 1500", "ms = 600000", 1);
    let mut script = service::Script::read(&script).unwrap();
    script.slots = Some(1);
    let (running, _, handle, _) = kept(script, BOUND_MS);
    let router = &running.router;
    let mut page = Page {
        items: BTreeMap::new(),
        cursor: None,
    };
    for title in ["First", "Second"] {
        assert_eq!(
            add_item(router, &item(title, json!([]), "trial")).await.0,
            StatusCode::OK
        );
    }
    for work in [2, 4] {
        assert_eq!(
            post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": work }))
                .await
                .0,
            StatusCode::OK
        );
        pass(500).await;
    }
    page.is_whole(router, &handle, "a work waiting for the slot the other takes")
        .await;
    assert_eq!(page.items[&4]["work"]["now"]["on"][0]["kind"], "slot");

    handle.stop(false, store::OnRestart::Held).await.unwrap();
    page.is_whole(router, &handle, "the engine asked to stop").await;
    assert_eq!(page.items[&4]["work"]["now"]["on"][0]["kind"], "stopping");
}

// The works of a project take turns at the merge, the one that waited longest first: a work that waits behind two others
// is told whose turn it is as the turn passes on, though no record of it grew.
#[tokio::test(start_paused = true)]
async fn the_items_a_page_holds_are_what_a_working_out_of_every_item_gives_while_works_wait_for_the_turn_of_their_project()
 {
    let taking = edit(
        trial_flow(),
        "cells/merge.toml",
        "outputs = [\"merged\"]",
        "outputs = [\"merged\"]\ntakes_turn = true",
    );
    let (running, _, handle, _) = kept_on(trial_script(), BOUND_MS, None, &taking);
    let router = &running.router;
    let mut page = Page {
        items: BTreeMap::new(),
        cursor: None,
    };
    for title in ["First", "Second", "Third"] {
        assert_eq!(
            add_item(router, &item(title, json!([]), "trial")).await.0,
            StatusCode::OK
        );
    }
    for work in [2, 4, 6] {
        assert_eq!(
            post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": work }))
                .await
                .0,
            StatusCode::OK
        );
    }
    pass(6000).await;
    page.is_whole(router, &handle, "each plan at its limit").await;
    // Each run at its limit waits for the owner to let it go on, as the call its wait names.
    for work in [2u64, 4, 6] {
        let call = page.items[&work]["work"]["waits"][0]["ends"]["halt"].as_u64().unwrap();
        assert_eq!(
            post(
                router,
                &format!("/api/v1/works/{work}/acts"),
                &json!({ "kind": "goOn", "halt": call })
            )
            .await
            .0,
            StatusCode::NO_CONTENT
        );
    }
    let mut holders: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
    for step in 0..400 {
        pass(250).await;
        page.is_whole(router, &handle, &format!("step {step} to the merges"))
            .await;
        for (number, item) in &page.items {
            for waited in item["work"]["now"]["on"].as_array().into_iter().flatten() {
                if waited["kind"] == "turn" {
                    let holder = waited["holder"].as_u64().unwrap();
                    // The lot that holds the turn is sent with the wait, its holder among its works.
                    let lot: Vec<u64> = (waited["lot"].as_array().unwrap().iter())
                        .map(|work| work.as_u64().unwrap())
                        .collect();
                    assert!(lot.contains(&holder), "{waited}");
                    holders.entry(*number).or_default().insert(holder);
                }
            }
        }
        if tested(&page).all(|item| item["work"]["now"]["kind"] == "merged") {
            break;
        }
    }
    let kinds: Vec<&Value> = tested(&page).map(|item| &item["work"]["now"]["kind"]).collect();
    assert_eq!(kinds, vec!["merged"; 3], "{holders:?}");
    assert!(
        holders.values().any(|holders| holders.len() >= 2),
        "a work was told of a turn that passed on: {holders:?}"
    );
}

// A work whose flow never ends changes with time alone as what it spent leaves the last 24 hours: its summary is worked
// out again then, and the pages are told to read the items, though nothing was recorded. The trial flow's merge is made
// an act that ends no work; the work waits for the owner at its plan's limit, after three rounds that each cost
// something, and nothing happens to it for a day.
#[tokio::test(start_paused = true)]
async fn a_work_whose_flow_never_ends_is_worked_out_again_and_told_as_its_spend_leaves_the_last_24_hours() {
    let mut flow = trial_flow();
    let merge = flow::act_file("merge");
    let act = (flow.files.get(&merge).expect("the trial flow's merge act")).replacen(
        "ends_work = true",
        "ends_work = false",
        1,
    );
    flow.files.insert(merge, act);
    let (running, _, handle, _) = kept_on(trial_script(), BOUND_MS, None, &flow);
    let router = &running.router;
    assert_eq!(
        add_item(router, &item("Endless", json!([]), "trial")).await.0,
        StatusCode::OK
    );
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 }))
            .await
            .0,
        StatusCode::OK
    );
    pass(60_000).await;
    let spent = |read: &Value| -> u64 {
        let items = read["items"].as_array().unwrap();
        let item = items.iter().find(|item| item["number"] == 2).expect("the item");
        item["work"]["lately"]["usdMicros"]
            .as_u64()
            .expect("the spend of a work that never ends")
    };
    let first = read(router, None).await;
    assert!(spent(&first) > 0, "its rounds cost something: {first}");
    let mut changes = handle.changes();
    pass(24 * 60 * 60 * 1000 + 60_000).await;
    let mut told = false;
    while let Ok(changed) = changes.try_recv() {
        told |= changed.items;
    }
    assert!(told, "the pages were told to read the items, with nothing recorded");
    let after = read(router, Some(&cursor(&first))).await;
    assert!(numbers(&after).contains(&2), "the item changed: {after}");
    assert_eq!(spent(&after), 0, "what it spent has left the last 24 hours");
}

// A work with a round under way changes with time with no record: its summary is worked out again once the bound has
// passed and not before, a work with nothing under way is not, and git is never asked again for time passing alone.
#[tokio::test(start_paused = true)]
async fn a_work_under_way_is_worked_out_again_after_the_bound_and_git_is_not_asked_again() {
    let script = trial_script_text().replacen("ms = 1500", "ms = 600000", 1);
    let (running, cache, _, looking) = kept(service::Script::read(&script).unwrap(), 10_000);
    let router = &running.router;
    for title in ["First", "Second"] {
        assert_eq!(
            add_item(router, &item(title, json!([]), "trial")).await.0,
            StatusCode::OK
        );
    }
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 }))
            .await
            .0,
        StatusCode::OK
    );
    pass(1000).await;
    let first = read(router, None).await;
    assert_eq!(first["items"][1]["work"]["now"]["kind"], "round", "{first}");
    let selected = format!(
        "/api/v1/items?since={}&bar={}",
        cursor(&first),
        first["items"][1]["number"]
    );
    let (built, asked) = (cache.built(), looking.asked());

    pass(3000).await;
    let before = get_json(router, &selected).await;
    assert_eq!(numbers(&before), Vec::<u64>::new());
    assert_eq!((cache.built(), looking.asked()), (built, asked), "not before the bound");

    // What git would say changes at any moment, but nothing says so by a record: no look is made after the bound.
    looking.lines.store(9, Ordering::SeqCst);
    pass(10_000).await;
    get_json(router, &selected).await;
    pass(100).await;
    assert_eq!(
        cache.built(),
        built + 1,
        "the work under way was worked out again, the other was not"
    );
    assert_eq!(looking.asked(), asked, "and git was not asked of it");
    // Nothing of the work's summary changed with the time bar, and the lines are those the last look found.
    let found = read(router, Some(&cursor(&first))).await;
    assert_eq!(numbers(&found), Vec::<u64>::new());
    let whole = read(router, None).await;
    assert_eq!(
        whole["items"][1]["work"]["changed"]["added"], 3,
        "the lines the last look found"
    );
}

#[tokio::test(start_paused = true)]
async fn a_cursor_read_refreshes_only_the_named_waiting_bar_and_carries_other_changes() {
    let script = trial_script_text().replacen("ms = 1500", "ms = 600000", 1);
    let mut script = service::Script::read(&script).unwrap();
    script.slots = Some(1);
    let (running, cache, _, _) = kept(script, 10_000);
    let router = &running.router;
    for (title, work) in [("Running", 2), ("Waiting", 4), ("Also waiting", 6)] {
        assert_eq!(
            add_item(router, &item(title, json!([]), "trial")).await.0,
            StatusCode::OK
        );
        assert_eq!(
            post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": work }))
                .await
                .0,
            StatusCode::OK
        );
    }
    pass(1_000).await;
    let first = read(router, None).await;
    let item_of = |work: u64| {
        first["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["work"]["number"] == work)
            .unwrap()["number"]
            .as_u64()
            .unwrap()
    };
    let (waiting, other) = (item_of(4), item_of(6));
    let built = cache.built();
    pass(10_001).await;
    assert!(numbers(&read(router, Some(&cursor(&first))).await).is_empty());
    assert_eq!(cache.built(), built, "no bar was requested");
    let picked = get_json(router, &format!("/api/v1/items?since={}&bar={waiting}", cursor(&first))).await;
    assert_eq!(picked["againAfterMs"], 10_000);
    assert_eq!(cache.built(), built + 1, "only the selected bar is rebuilt");
    let switched = get_json(router, &format!("/api/v1/items?since={}&bar={other}", cursor(&picked))).await;
    assert_eq!(cache.built(), built + 2, "switching asks for the other bar");
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "close", "item": 4 }))
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    let after = get_json(
        router,
        &format!("/api/v1/items?since={}&bar={other}", cursor(&switched)),
    )
    .await;
    assert!(
        numbers(&after).contains(&waiting),
        "the unselected work's close is sent on the same cursor"
    );
}

// The page reads again as the bound passes, each time after the response it was last given: none of those reads starts
// a look, and a new record of the work starts one, which finds what git says of the work as it then stands.
#[tokio::test(start_paused = true)]
async fn a_work_under_way_is_looked_at_for_each_new_record_and_never_for_time_passing() {
    let script = trial_script_text().replacen("ms = 1500", "ms = 600000", 1);
    let (running, _, _, looking) = kept(service::Script::read(&script).unwrap(), 10_000);
    let router = &running.router;
    assert_eq!(
        add_item(router, &item("First", json!([]), "trial")).await.0,
        StatusCode::OK
    );
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 }))
            .await
            .0,
        StatusCode::OK
    );
    pass(1000).await;
    let first = read(router, None).await;
    assert_eq!(first["items"][1]["work"]["now"]["kind"], "round", "{first}");
    let (mut last, asked) = (cursor(&first), looking.asked());
    for time in 1..=3 {
        pass(10_000).await;
        let read = get_json(
            router,
            &format!("/api/v1/items?since={last}&bar={}", first["items"][1]["number"]),
        )
        .await;
        last = cursor(&read);
        pass(10).await;
        assert_eq!(looking.asked(), asked, "the read {time} after the first started a look");
    }
    // The work has a new record, and git says more of it now.
    looking.lines.store(9, Ordering::SeqCst);
    let close = json!({ "kind": "close", "item": 2 });
    assert_eq!(
        post(router, "/api/v1/engine/acts", &close).await.0,
        StatusCode::NO_CONTENT
    );
    read(router, Some(&last)).await;
    pass(100).await;
    assert_eq!(looking.asked(), asked + 1, "one new record, one look");
    // Whether the look ended before the read that started it gave its answer or after it, the item changed since the
    // read before the record is the work, with the lines the look found.
    let found = read(router, Some(&last)).await;
    assert_eq!(found["items"][0]["work"]["changed"]["added"], 9);
    assert_eq!(looking.asked(), asked + 1, "and no second look was made");
}

// A page that gives up a read after the loop checked the items, and before the looks it started were taken in hand, leaves
// no work marked as looked at that nothing looks at: the next read is given, with the lines.
#[tokio::test(start_paused = true)]
async fn a_read_the_page_gave_up_does_not_leave_a_work_waiting_for_a_look_that_nothing_makes() {
    let (running, _, _, looking) = kept(trial_script(), BOUND_MS);
    let router = running.router.clone();
    assert_eq!(
        add_item(&router, &item("First", json!([]), "trial")).await.0,
        StatusCode::OK
    );
    // The request is polled once, which asks the loop, and given up before the loop answers: the loop still checks the
    // items, as it was asked.
    {
        let mut request = std::pin::pin!(read(&router, None));
        std::future::poll_fn(|cx| {
            assert!(request.as_mut().poll(cx).is_pending(), "the loop has not answered yet");
            std::task::Poll::Ready(())
        })
        .await;
    }
    let next = tokio::time::timeout(Duration::from_secs(5), read(&router, None))
        .await
        .expect("the next read is given");
    assert_eq!(next["items"][1]["work"]["changed"]["added"], 3);
    assert_eq!(
        looking.asked(),
        2,
        "one look was made of each of the two works, the home's and the item's, whoever asked"
    );
}

/// The trial flow's script, as its text.
fn trial_script_text() -> String {
    std::fs::read_to_string(crate::routes::trial_dir().join("script.toml")).unwrap()
}

// A read does not wait for what git says of a work whose lines it has: it gives them as they were, starts one look,
// and the page is told, and given the new lines, once the look ends.
#[tokio::test(start_paused = true)]
async fn a_read_does_not_wait_for_git_and_the_page_is_told_when_the_look_ends() {
    let (running, _, _, looking) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    greeted(router).await;
    let first = read(router, None).await;
    assert_eq!(first["items"][1]["work"]["changed"]["added"], 3);
    assert_eq!(looking.asked(), 2, "a look of the home's work and of the item's");
    let request = Request::builder().uri("/api/v1/changes").body(Body::empty()).unwrap();
    let mut stream = router.clone().oneshot(request).await.unwrap().into_body();
    next(&mut stream).await;

    // The work moves, which makes what git said old, and the look takes as long as the test lets it.
    looking.waits.store(true, Ordering::SeqCst);
    looking.lines.store(7, Ordering::SeqCst);
    let close = json!({ "kind": "close", "item": 2 });
    assert_eq!(
        post(router, "/api/v1/engine/acts", &close).await.0,
        StatusCode::NO_CONTENT
    );
    let answered = tokio::time::timeout(Duration::from_secs(1), read(router, Some(&cursor(&first)))).await;
    let held = answered.expect("the read does not wait for the look");
    assert_eq!(
        held["items"][0]["work"]["changed"]["added"], 3,
        "the lines as they were"
    );
    pass(10).await;
    assert_eq!(looking.asked(), 3, "one look more, of the item that moved");
    // A second read while the look runs starts no second one.
    let again = tokio::time::timeout(Duration::from_secs(1), read(router, Some(&cursor(&held))))
        .await
        .expect("nor does this one");
    pass(10).await;
    assert_eq!(looking.asked(), 3, "{again}");

    // The look ends: the stream says that items changed, and the next read gives the new lines.
    looking.let_end.add_permits(1);
    pass(100).await;
    let mut said = String::new();
    while !said.contains("\"items\":true") {
        said = next(&mut stream).await;
    }
    let found = read(router, Some(&cursor(&again))).await;
    assert_eq!(numbers(&found), vec![2]);
    assert_eq!(found["items"][0]["work"]["changed"]["added"], 7);
}

// A work no look has ended for is given at once, saying so and with no lines, on the list and on its own page; once
// the look ends, both give the lines and no longer say it. Fails where a read waits for the look, as every read did
// after a start for the look at every work.
#[tokio::test(start_paused = true)]
async fn a_read_waits_for_no_look_and_says_which_has_not_ended() {
    let (running, _, _, looking) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    looking.waits.store(true, Ordering::SeqCst);
    assert_eq!(
        add_item(router, &item("First", json!([]), "trial")).await.0,
        StatusCode::OK
    );
    let looked = |work: &Value| (work["changed"]["added"].clone(), work["lookPending"].clone());
    let held = tokio::time::timeout(Duration::from_secs(5), read(router, None))
        .await
        .expect("the read does not wait for the look");
    assert_eq!(looked(&held["items"][1]["work"]), (Value::Null, json!(true)));
    let page = tokio::time::timeout(Duration::from_secs(5), get_json(router, "/api/v1/works/2"))
        .await
        .expect("the work's page does not wait for the look");
    assert_eq!(looked(&page["summary"]), (Value::Null, json!(true)));
    // The home's work and the item's each wait for a first look.
    looking.let_end.add_permits(2);
    pass(100).await;
    let after = read(router, Some(&cursor(&held))).await;
    assert_eq!(numbers(&after), vec![1, 2]);
    assert_eq!(looked(&after["items"][1]["work"]), (json!(3), Value::Null));
    let page = get_json(router, "/api/v1/works/2").await;
    assert_eq!(looked(&page["summary"]), (json!(3), Value::Null));
}

// A look that could not be made gives no lines, from the read on that follows it, and not those of what the work was:
// it is made again when the work has a new record, and neither at every read nor once the bound has passed.
#[tokio::test(start_paused = true)]
async fn a_look_that_failed_gives_no_lines_and_is_made_again_when_the_work_moves() {
    let (running, _, _, looking) = kept(trial_script(), 10_000);
    let router = &running.router;
    greeted(router).await;
    let first = read(router, None).await;
    assert_eq!(first["items"][1]["work"]["changed"]["added"], 3);

    looking.waits.store(true, Ordering::SeqCst);
    looking.fails.store(true, Ordering::SeqCst);
    let close = json!({ "kind": "close", "item": 2 });
    assert_eq!(
        post(router, "/api/v1/engine/acts", &close).await.0,
        StatusCode::NO_CONTENT
    );
    let held = tokio::time::timeout(Duration::from_secs(1), read(router, Some(&cursor(&first))))
        .await
        .expect("the read does not wait for the look");
    assert_eq!(numbers(&held), vec![2]);
    assert_eq!(
        held["items"][0]["work"]["changed"]["added"], 3,
        "while the look runs, the lines as they were"
    );
    pass(10).await;
    let asked = looking.asked();
    looking.waits.store(false, Ordering::SeqCst);
    looking.let_end.add_permits(1);
    pass(100).await;
    let failed = read(router, Some(&cursor(&held))).await;
    assert_eq!(numbers(&failed), vec![2]);
    assert_eq!(
        failed["items"][0]["work"]["changed"],
        Value::Null,
        "the lines of what the work was are gone"
    );

    // Not made again at every read, nor once the bound has passed, but when the work moves.
    for _ in 0..3 {
        pass(10_000).await;
        read(router, Some(&cursor(&failed))).await;
    }
    assert_eq!(looking.asked(), asked, "until the work moves again");
    // Meanwhile the page still says it could not look, and why.
    let still = read(router, None).await;
    assert_eq!(still["items"][1]["work"]["changed"], Value::Null);
    assert_eq!(still["items"][1]["work"]["lookFailed"], "git is not there");
    looking.fails.store(false, Ordering::SeqCst);
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 }))
            .await
            .0,
        StatusCode::OK
    );
    read(router, None).await;
    pass(100).await;
    let mended = read(router, None).await;
    assert_eq!(mended["items"][1]["work"]["changed"]["added"], 3);
}

// The page of a work and the list give one summary of it, and the command line's list of pull requests reads the items
// kept too.
#[tokio::test(start_paused = true)]
async fn the_page_of_a_work_and_the_list_give_the_same_summary() {
    let (running, cache, _, _) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    greeted(router).await;
    let listed = read(router, None).await["items"][1]["work"].clone();
    let built = cache.built();
    let page = get_json(router, "/api/v1/works/2").await["summary"].clone();
    assert_eq!(page, listed);
    let (status, _, _) = crate::routes::ask(router, axum::http::Method::GET, "/api/v1/pulls").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cache.built(), built, "neither worked the summary out again");
}

// A look that was asked before the work moved again, and ended with what the item already said, is not the look of the
// work as it stands: the page, which reads again only where it is told, is told, or a look of the work as it stands is
// made, so that the lines do not stay those of before the work's last record until something else makes the page read.
#[tokio::test(start_paused = true)]
async fn a_look_that_ends_after_the_work_moved_again_leaves_no_old_lines_until_something_else_is_read() {
    let (running, _, _, looking) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    greeted(router).await;
    let first = read(router, None).await;
    assert_eq!(first["items"][1]["work"]["changed"]["added"], 3);
    let request = Request::builder().uri("/api/v1/changes").body(Body::empty()).unwrap();
    let mut stream = router.clone().oneshot(request).await.unwrap().into_body();
    next(&mut stream).await;

    // The work moves, and the look the read starts is held.
    looking.waits.store(true, Ordering::SeqCst);
    let close = json!({ "kind": "close", "item": 2 });
    assert_eq!(
        post(router, "/api/v1/engine/acts", &close).await.0,
        StatusCode::NO_CONTENT
    );
    let held = read(router, Some(&cursor(&first))).await;
    pass(10).await;
    assert_eq!(
        looking.asked(),
        3,
        "the home's look and the item's, and one more of the item that moved"
    );
    // It moves again while the look is held, and the read after that starts no second look.
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 }))
            .await
            .0,
        StatusCode::OK
    );
    read(router, Some(&cursor(&held))).await;
    pass(10).await;
    assert_eq!(looking.asked(), 3);
    // What the page was told so far is read and gone.
    while tokio::time::timeout(Duration::from_millis(500), next(&mut stream))
        .await
        .is_ok()
    {}

    // The held look ends with the lines the item has, and git says more afterwards.
    looking.let_end.add_permits(1);
    pass(50).await;
    looking.lines.store(9, Ordering::SeqCst);
    let mut told = false;
    while let Ok(said) = tokio::time::timeout(Duration::from_millis(500), next(&mut stream)).await {
        told |= said.contains("\"items\":true");
    }
    assert!(
        told || looking.asked() >= 4,
        "no notice of the items and no look of the work as it stands, asked {} looks",
        looking.asked()
    );
}

// What git says of a work cannot make every later read of the items wait for ever: a look whose carrier broke, as a
// task that ended with a panic, is a look that failed, which gives the work no lines and is made again when the work
// moves.
#[tokio::test(start_paused = true)]
async fn a_look_whose_carrier_broke_is_a_look_that_failed_and_no_read_waits_for_it_for_ever() {
    let (running, _, _, looking) = kept(trial_script(), 10_000);
    let router = &running.router;
    looking.panics.store(true, Ordering::SeqCst);
    assert_eq!(
        add_item(router, &item("First", json!([]), "trial")).await.0,
        StatusCode::OK
    );
    let read = tokio::time::timeout(Duration::from_secs(5), read(router, None))
        .await
        .expect("the read is given though the look broke");
    assert_eq!(numbers(&read), vec![1, 2]);
    assert_eq!(read["items"][1]["work"]["changed"], Value::Null);
    // Made again once the work has moved, and then it gives the lines.
    looking.panics.store(false, Ordering::SeqCst);
    pass(10_000).await;
    assert_eq!(
        post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 }))
            .await
            .0,
        StatusCode::OK
    );
    tokio::time::timeout(Duration::from_secs(5), self::read(router, None))
        .await
        .expect("the next read is given");
    pass(100).await;
    let mended = tokio::time::timeout(Duration::from_secs(5), self::read(router, None))
        .await
        .expect("and the one after");
    assert_eq!(mended["items"][1]["work"]["changed"]["added"], 3);
}

// A work nothing is under way for, and an item held, are what a whole working out gives however long they have stood
// since they were worked out: nothing in a summary but a round or a call under way, and the time bar of a work that has
// not ended, moves with time alone, and the bar is worked out again only for the item a read asks it of.
#[tokio::test(start_paused = true)]
async fn the_items_of_works_waiting_or_held_are_what_a_working_out_gives_hours_after_they_were_worked_out() {
    let (running, cache, handle, _) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    let mut page = Page {
        items: BTreeMap::new(),
        cursor: None,
    };
    rooted(router, "trial").await;
    greeted(router).await;
    assert_eq!(
        add_item(router, &item("Held", json!([3]), "trial")).await.0,
        StatusCode::OK
    );
    page.is_whole(router, &handle, "a work waiting for the owner and one held")
        .await;
    assert_eq!(page.items[&3]["work"]["now"]["kind"], "waits");
    let built = cache.built();
    for hour in 1..=3 {
        pass(3_600_000).await;
        page.is_whole(router, &handle, &format!("{hour} hours on")).await;
    }
    // Nothing was worked out again for time alone, and what the page holds is still what a whole working out gives.
    assert_eq!(cache.built(), built);
}

// Two pages that hold different cursors are each given what changed since their own, and no change is lost between them.
#[tokio::test(start_paused = true)]
async fn pages_with_different_cursors_are_each_given_what_changed_since_their_own() {
    let (running, _, _, _) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    for title in ["First", "Second", "Third"] {
        assert_eq!(
            add_item(router, &item(title, json!([]), "trial")).await.0,
            StatusCode::OK
        );
    }
    let c0 = read(router, None).await;
    let retitle = |item: u64, title: &str| json!({ "why": "Say what it is", "changes": [{ "kind": "title", "item": item, "title": title }] });
    assert_eq!(
        post(router, "/api/v1/items/changes", &retitle(2, "First, narrowed"))
            .await
            .0,
        StatusCode::OK
    );
    let c1 = read(router, Some(&cursor(&c0))).await;
    assert_eq!(numbers(&c1), vec![2]);
    assert_eq!(
        post(router, "/api/v1/items/changes", &retitle(6, "Third, narrowed"))
            .await
            .0,
        StatusCode::OK
    );
    let c2 = read(router, Some(&cursor(&c1))).await;
    assert_eq!(numbers(&c2), vec![6]);
    // The page that stayed at the first cursor is given both, the one at the second only the second's.
    assert_eq!(numbers(&read(router, Some(&cursor(&c0))).await), vec![2, 6]);
    assert_eq!(numbers(&read(router, Some(&cursor(&c1))).await), vec![6]);
    assert_eq!(numbers(&read(router, Some(&cursor(&c2))).await), Vec::<u64>::new());
    // Changing an item back to what it was is a change too.
    assert_eq!(
        post(router, "/api/v1/items/changes", &retitle(2, "First")).await.0,
        StatusCode::OK
    );
    let back = read(router, Some(&cursor(&c2))).await;
    assert_eq!(
        (numbers(&back), back["items"][0]["title"].clone()),
        (vec![2], json!("First"))
    );
}

// The main dependency of an ended item moves as the item that had it lets go of it: the ended item is given again, though
// nothing of its own happened and no item that changed depends on it any more. Fails where the page keeps it under the
// item it left.
#[tokio::test(start_paused = true)]
async fn an_ended_item_is_given_again_as_the_item_it_stood_under_lets_go_of_it() {
    let (running, _, handle, _) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    let mut page = Page {
        items: BTreeMap::new(),
        cursor: None,
    };
    rooted(router, "trial").await;
    add_item(router, &item("Depended on", json!([]), "trial")).await;
    add_item(router, &item("Had it", json!([3]), "trial")).await;
    let main = json!({ "why": "Say where it stands", "changes": [{ "kind": "main", "item": 5, "on": 3 }] });
    assert_eq!(post(router, "/api/v1/items/changes", &main).await.0, StatusCode::OK);
    let cancel = json!({ "kind": "cancel" });
    assert_eq!(
        post(router, "/api/v1/works/3/acts", &cancel).await.0,
        StatusCode::NO_CONTENT
    );
    pass(5000).await;
    page.is_whole(router, &handle, "the depended on item ended").await;
    assert_eq!(page.items[&3]["mainDependent"], json!(5));
    let let_go = json!({ "why": "No longer needed", "changes": [{ "kind": "noLongerDependsOn", "item": 5, "on": 3 }] });
    assert_eq!(post(router, "/api/v1/items/changes", &let_go).await.0, StatusCode::OK);
    page.is_whole(router, &handle, "the dependency let go").await;
    assert_ne!(page.items[&3]["mainDependent"], json!(5));
}

/// What a `wait` with a mark and a read of the items with a cursor go over, each the first after a change: the works
/// gone over and the items a check looked at, for each, first in a history where no work has ended and again in the same
/// history after one more item was added and cancelled. The change is a message in the talk of item #1, the root, or,
/// where `of_their_home` says, a new title of the home the items stand under.
async fn read_before_and_after_one_ends(of_their_home: bool) -> [[(u64, usize); 2]; 2] {
    let (running, cache, handle, _) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    // One home for every item added, the project's root, so that no home of its own, which never ends, is added beside
    // each. No item is let on: what a read goes over is the same whether or not a round is under way.
    let home = crate::routes::rooted(router, "trial").await;
    let under_home = async |title: &str| {
        let mut new = item(title, json!([]), "trial");
        new["under"] = json!([home]);
        let (status, answer) = super::post(router, "/api/v1/items", &new).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        answer["work"].as_u64().expect("the item has a work")
    };
    under_home("Going").await;
    pass(5000).await;
    let visited = async || {
        let visited = handle.read_at(|driver, _| driver.works_visited()).await;
        visited.unwrap_or_else(|refusal| panic!("{refusal:?}"))
    };
    let waits = async |since: &str| {
        let answer = super::get_json(router, &format!("/api/v1/attention?since={since}")).await;
        answer["mark"].as_str().expect("a mark").to_string()
    };
    // A message in a talk, which starts no look at a repository: what it changed is all there is to take in.
    let change = async |after: u64| {
        if of_their_home {
            let title = json!({ "kind": "title", "item": home, "title": format!("Home, change {after}") });
            let asked = json!({ "why": "Say what it is", "changes": [title] });
            assert_eq!(post(router, "/api/v1/items/changes", &asked).await.0, StatusCode::OK);
            pass(2000).await;
            return;
        }
        let said = json!({ "to": "architect", "after": after, "text": "Where is it?" });
        let (status, answer) = super::post_as(router, "/api/v1/items/1/talk", &said, Some("owner")).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        pass(2000).await;
    };
    // The first reads start the looks at the repositories and take in what was added and cancelled; what follows each
    // count of them is taken in the same way.
    let first = read(router, None).await;
    let mut cursor_now = cursor(&first);
    let mut said = 0;
    let mut counted = async || {
        pass(2000).await;
        let whole = super::get_json(router, "/api/v1/attention").await;
        let since = waits(whole["mark"].as_str().expect("a mark")).await;
        pass(2000).await;
        cursor_now = cursor(&read(router, Some(&cursor_now)).await);
        change(said).await;
        let (before, looked) = (visited().await, cache.looked());
        waits(&since).await;
        let waited = (visited().await - before, cache.looked() - looked);
        change(said + 1).await;
        said += 2;
        let (before, looked) = (visited().await, cache.looked());
        cursor_now = cursor(&read(router, Some(&cursor_now)).await);
        [waited, (visited().await - before, cache.looked() - looked)]
    };
    let none = counted().await;
    let work = under_home("Ended").await;
    let cancel = json!({ "kind": "cancel" });
    assert_eq!(
        post(router, &format!("/api/v1/works/{work}/acts"), &cancel).await.0,
        StatusCode::NO_CONTENT
    );
    pass(5000).await;
    // Taken in by both kinds of read before the count, as what changed once is read once.
    super::get_json(router, "/api/v1/attention").await;
    read(router, None).await;
    [none, counted().await]
}

// A `wait` with a mark and a read of the items after a change go over no work that has ended and has nothing under way.
#[tokio::test(start_paused = true)]
async fn a_read_of_the_items_goes_over_no_work_that_has_settled() {
    let [none, one] = read_before_and_after_one_ends(false).await;
    assert_eq!(one, none);
}

// A home is changed as any item is, as by a new title, and by each item of its own that ends: a `wait` and a read of the
// items after it go over none of the items under it that ended and have nothing under way. Fails where a change of a
// work has every item it depends on looked at again, those that have settled among them.
#[tokio::test(start_paused = true)]
async fn a_read_after_a_change_of_a_home_goes_over_no_settled_item_under_it() {
    let [none, one] = read_before_and_after_one_ends(true).await;
    assert_eq!(one, none);
}

// What stands for every planner is gathered once for each change, whatever the number of `wait`s that read it after it:
// once the looks have ended, a read with nothing taken since gathers nothing, and the first after a change gathers
// once.
#[tokio::test(start_paused = true)]
async fn what_stands_for_every_wait_is_gathered_once_for_each_change() {
    let (running, cache, _, _) = kept(trial_script(), BOUND_MS);
    let router = &running.router;
    greeted(router).await;
    pass(2000).await;
    let wait = async || {
        let answer = super::get_json(router, "/api/v1/attention").await;
        assert!(answer["mark"].is_string(), "{answer}");
    };
    // The first starts the looks at the repositories, whose ends change what the pages are given.
    wait().await;
    pass(2000).await;
    wait().await;
    let gathered = cache.gathers();
    wait().await;
    wait().await;
    assert_eq!(cache.gathers(), gathered, "nothing was taken since");
    assert_eq!(
        add_item(router, &item("Second", json!([]), "trial")).await.0,
        StatusCode::OK
    );
    pass(2000).await;
    wait().await;
    pass(2000).await;
    wait().await;
    let settled = cache.gathers();
    wait().await;
    wait().await;
    assert_eq!(cache.gathers(), settled, "nothing was taken since");
    // A message in a talk, which starts no look at a repository.
    let said = json!({ "to": "architect", "after": 0, "text": "Where is it?" });
    let (status, answer) = super::post_as(router, "/api/v1/items/1/talk", &said, Some("owner")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    pass(2000).await;
    let before = cache.gathers();
    wait().await;
    wait().await;
    assert_eq!(cache.gathers(), before + 1, "one change, gathered once");
}

// A request held open for `wait` is answered as the engine adds an observation, which no work's record keeps. Fails where
// what was gathered for every planner is given again though the engine took something since.
#[tokio::test(start_paused = true)]
async fn a_held_wait_is_answered_as_the_engine_adds_an_observation() {
    let (running, _, handle, _) = kept(trial_script(), BOUND_MS);
    let router = running.router.clone();
    greeted(&router).await;
    pass(2000).await;
    let whole = super::get_json(&router, "/api/v1/attention").await;
    let marked = whole["mark"].as_str().expect("a mark").to_string();
    let asking = router.clone();
    let held =
        tokio::spawn(
            async move { super::get_json(&asking, &format!("/api/v1/attention?since={marked}&wait=3600")).await },
        );
    pass(1000).await;
    assert!(!held.is_finished(), "answered with nothing new standing");
    handle.checkout_left(
        "trial",
        store::CheckoutLeft::Unfinished(store::UnfinishedUpdate {
            checkout: "the checkout".to_string(),
            commit: None,
            why: "it was not clean".to_string(),
        }),
    );
    pass(1000).await;
    assert!(held.is_finished(), "the observation did not wake the held request");
    let answer = held.await.expect("the request is answered");
    let kinds: Vec<&Value> = (answer["lines"].as_array().expect("the lines").iter())
        .map(|line| &line["kind"])
        .collect();
    assert_eq!(kinds, [&json!("observed")], "{answer}");
}
