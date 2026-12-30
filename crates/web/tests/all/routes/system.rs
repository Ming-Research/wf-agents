//! `GET /api/v1/system`: how the system went over a span, worked out from the works' records: what was produced, what
//! was spent and on what, and the rounds that failed; the span cut into the weeks the page gives.

use axum::http::StatusCode;
use serde_json::{Value, json};
use store::Store;

use crate::routes::{
    START, add_item, get_json, greeted, levels, pass, post, refused, running_kept, running_scripted, trial_flow,
    trial_script, unscripted,
};

const DAY: u64 = 24 * 60 * 60 * 1000;

/// The trial item, its plan's first round handing in the plan, added and let on: within a minute it has merged.
async fn merged() -> crate::routes::Running {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    unscripted(&mut script.flows.get_mut("trial").unwrap().rounds[0]);
    let running = running_scripted(Box::new(store), dir, script);
    let router = &running.router;
    let item = json!({
        "title": "Greet the user",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Greet the user, please.", "value": null }],
    });
    assert_eq!(add_item(router, &item).await.0, StatusCode::OK);
    let resumed = post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 })).await;
    assert_eq!(resumed.0, StatusCode::OK, "{}", resumed.1);
    pass(60_000).await;
    // It merged when the merge's run finished, the last finish of all its runs.
    let page = get_json(router, "/api/v1/works/2").await;
    let steps = page["steps"].as_array().unwrap();
    let merge = (steps.iter().rev())
        .find(|s| s["kind"] == "run" && s["end"]["kind"] == "finished")
        .expect("a run finished");
    assert_eq!(
        page["summary"]["now"],
        json!({ "kind": "merged", "time": merge["end"]["time"] })
    );
    running
}

#[tokio::test(start_paused = true)]
async fn all_time_gives_the_merge_and_what_was_spent_on_each_cell_and_model() {
    let running = merged().await;
    let router = &running.router;
    let system = get_json(router, "/api/v1/system").await;
    // What the calls of the rounds under way have come to is a route of its own, and nothing is under way once the work
    // has merged.
    assert_eq!(get_json(router, "/api/v1/system/under-way").await, json!([]));
    let work = get_json(router, "/api/v1/works/2").await;
    let spent = work["summary"]["spent"].clone();
    assert_eq!(system["from"], Value::Null);
    assert_eq!(
        system["redMain"],
        json!([]),
        "no check read a failed test on main: {system}"
    );
    assert_eq!(
        system["unreadableMain"],
        json!([]),
        "no look at a head of main failed: {system}"
    );
    assert_eq!(system["spent"], spent, "every round ended in all time: {system}");
    assert_eq!(system["byWork"], json!([{ "work": 2, "item": 2, "spent": spent }]));
    assert_eq!(system["byProject"], json!([{ "project": "trial", "spent": spent }]));
    let merged = &system["merged"].as_array().unwrap()[..];
    assert_eq!(merged.len(), 1, "{system}");
    assert_eq!(
        (merged[0]["work"].clone(), merged[0]["item"].clone()),
        (json!(2), json!(2))
    );
    assert_eq!(merged[0]["from"], work["summary"]["from"]);
    assert_eq!(merged[0]["spent"], spent);
    assert!(merged[0]["at"].as_u64().unwrap() > START, "{system}");
    // The item and the home it stands under were added at the start.
    let mut added = system["added"].as_array().unwrap().clone();
    added.sort_by_key(|added| added["item"].as_u64());
    assert_eq!(
        added,
        [
            json!({ "work": 1, "item": 1, "at": START }),
            json!({ "work": 2, "item": 2, "at": START })
        ]
    );
    assert_eq!(system["cancelled"], json!([]));
    assert_eq!(system["failed"], json!([]));
    let cells: Vec<&str> = (system["byCell"].as_array().unwrap().iter())
        .map(|c| c["cell"].as_str().unwrap())
        .collect();
    for cell in ["plan", "build", "review", "merge"] {
        assert!(cells.contains(&cell), "{cell} spent nothing: {system}");
    }
    let rounds = |list: &Value| -> u64 {
        (list.as_array().unwrap().iter())
            .map(|x| x["spent"]["rounds"].as_u64().unwrap())
            .sum()
    };
    assert_eq!(rounds(&system["byCell"]), spent["rounds"].as_u64().unwrap());
    assert_eq!(rounds(&system["byModel"]), spent["rounds"].as_u64().unwrap());
    // The merge is the engine's own act, its one round on no model, apart from the agents' rounds.
    let acts = (system["byModel"].as_array().unwrap().iter())
        .find(|m| m["on"]["kind"] == "act")
        .expect("the merge's round");
    assert_eq!(acts["spent"]["rounds"], 1, "{system}");
    // The rounds the trial's script runs record no try, and the merge's act has no level: no round is at any level, so
    // the page is told of none, whichever way a round with no level could be counted wrongly.
    assert_eq!(
        system["byLevel"],
        json!([]),
        "no round of this work is at a level: {system}"
    );
    assert_eq!(system["weeks"], json!([]), "all time is not cut into weeks");
    // 2026-11-10 is a Tuesday: everything happened in the week that began on the Monday before, and nothing in the
    // week before it.
    let (week, before) = (START - DAY, START - 8 * DAY);
    let weeks = get_json(router, &format!("/api/v1/system?weeks={week},{before}")).await;
    assert_eq!(weeks["from"], before, "the span begins with its earliest week");
    let nothing = json!({ "usdMicros": 0, "inputTokens": 0, "cacheWrittenTokens": 0, "unsplitTokens": 0, "cachedTokens": 0, "outputTokens": 0, "workingMs": 0, "rounds": 0 });
    // What the works waited for in each week is told in the test of its own; here what each week counts of the rest.
    let mut counted = weeks["weeks"].clone();
    for week in counted.as_array_mut().unwrap() {
        assert!(week.as_object_mut().unwrap().remove("waited").is_some(), "{week}");
    }
    assert_eq!(
        counted,
        json!([
            {
                "start": week, "spent": spent, "pinged": nothing, "merged": 1, "cancelled": 0, "added": 2, "sentBack": 0,
                "failed": 0, "outsideMain": 0, "unreachable": 0
            },
            {
                "start": before, "spent": nothing, "pinged": nothing, "merged": 0, "cancelled": 0, "added": 0,
                "sentBack": 0, "failed": 0, "outsideMain": 0, "unreachable": 0
            },
        ])
    );
}

// What the engine says of main's commits: the commits that came in by no pull request of a work it merged, from after
// the latest work it merged and kept no pull request for (here the one work, which the script's carriers merged without
// one), and the merges recorded that main does not hold. The loop is told the commits main has, as its watch says them;
// before it is told any, nothing is said of the project, and a read that failed is said with why and counts none. Seconds
// of paused time, in one run of the engine.
#[tokio::test(start_paused = true)]
async fn the_system_says_which_commits_of_main_came_in_outside_the_flow() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let carriers = service::Scripted::new({
        let mut script = trial_script();
        unscripted(&mut script.flows.get_mut("trial").unwrap().rounds[0]);
        script
    })
    .carriers(&crate::routes::projects());
    let (running, _, handle) = running_kept(
        Box::new(store),
        dir,
        carriers,
        &trial_flow(),
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let item = json!({
        "title": "Greet the user",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Greet the user, please.", "value": null }],
    });
    assert_eq!(add_item(router, &item).await.0, StatusCode::OK);
    post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 })).await;
    pass(60_000).await;
    let page = get_json(router, "/api/v1/works/2").await;
    let merged = page["summary"]["now"]["time"].as_u64().expect("it merged");
    let system = get_json(router, "/api/v1/system").await;
    assert_eq!(
        system["outsideMain"],
        json!([]),
        "nothing is said before the watch says the commits"
    );
    let commit = |sha: &str, time: u64, pulls: Vec<u64>| driver::main_line::MainCommit {
        sha: sha.to_string(),
        time,
        author: "Ada".to_string(),
        subject: format!("Commit {sha}"),
        pulls,
    };
    let mut read = lined(vec![
        commit("before", merged - 1, vec![]),
        commit("by-hand", merged + 1, vec![40]),
        commit("pushed", merged + 2, vec![]),
    ]);
    // A commit main holds that is not by the installation's identity, as GitHub's own merge makes one.
    read.not_by = vec![driver::main_line::NotByIdentity {
        sha: "by-github".to_string(),
        time: merged + 1,
        author: "Ada <ada@example.org>".to_string(),
        committer: "GitHub <noreply@github.com>".to_string(),
        subject: "Merge it".to_string(),
    }];
    handle.main_line("trial", Ok(Some(read)));
    pass(1).await;
    let system = get_json(router, "/api/v1/system").await;
    let main = &system["outsideMain"];
    assert_eq!(main.as_array().unwrap().len(), 1, "{system}");
    assert_eq!(main[0]["project"], "trial");
    assert_eq!(
        main[0]["since"], merged,
        "commits are counted from the merge the engine kept no pull request for"
    );
    assert_eq!(main[0]["untold"], json!([{ "work": 2, "item": 2, "at": merged }]));
    let shas: Vec<&str> = (main[0]["commits"].as_array().unwrap().iter())
        .map(|c| c["sha"].as_str().unwrap())
        .collect();
    assert_eq!(
        shas,
        ["pushed", "by-hand"],
        "the latest first, the one before the merge not counted: {system}"
    );
    assert_eq!(main[0]["unreachable"], json!([]));
    assert_eq!(
        main[0]["notBy"],
        json!([{
            "sha": "by-github", "time": merged + 1, "author": "Ada <ada@example.org>",
            "committer": "GitHub <noreply@github.com>", "subject": "Merge it"
        }]),
        "{system}"
    );
    // Each week counts them where they were committed.
    let week = START - DAY;
    let weeks = get_json(router, &format!("/api/v1/system?weeks={week}")).await;
    assert_eq!(weeks["weeks"][0]["outsideMain"], 2, "{weeks}");
    assert_eq!(weeks["weeks"][0]["unreachable"], 0);
    // A look that failed is said with why, and counts no commit and no merge.
    handle.main_line("trial", Err("git failed".to_string()));
    pass(1).await;
    let failed = get_json(router, "/api/v1/system").await;
    assert_eq!(failed["outsideMain"][0]["cannot"]["kind"], "unreadable", "{failed}");
    assert_eq!(failed["outsideMain"][0]["cannot"]["why"], "git failed");
    assert_eq!(failed["outsideMain"][0]["commits"], json!([]));
    // A host with no pull requests is said so.
    handle.main_line("trial", Ok(None));
    pass(1).await;
    let without = get_json(router, "/api/v1/system").await;
    assert_eq!(
        without["outsideMain"][0]["cannot"],
        json!({ "kind": "without" }),
        "{without}"
    );
}

/// The trial's agents, whose first round of the work W2 says the pull request #10 it is checked through, and whose later
/// rounds say #11 in its place.
struct Repulling {
    agents: std::sync::Arc<dyn service::Rounds>,
    said: std::sync::atomic::AtomicUsize,
}

impl service::Rounds for Repulling {
    fn give(&self, round: service::Round, reply: service::RoundReply) {
        if round.work.0 == 2 {
            let n = self.said.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let number = if n == 0 { 10 } else { 11 };
            reply
                .hosting()
                .pulled(number, format!("https://github.com/o/r/pull/{number}"));
        }
        self.agents.give(round, reply);
    }

    fn stop(&self, round: service::Round, reply: service::RoundReply) {
        self.agents.stop(round, reply);
    }
}

// A work that was checked through two pull requests is the work of the latest alone, as the engine keeps them: a commit
// of the first, left and not merged by the engine, is outside the flow where someone merges it into main, and the first
// is no merge main fails to hold; the latest is a merge main fails to hold where no commit came in by it. The span cuts
// both lists and each week counts the ones that happened in it. Seconds of paused time, in one run of the engine.
#[tokio::test(start_paused = true)]
async fn a_work_with_two_pull_requests_is_the_work_of_the_latest_alone() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    unscripted(&mut script.flows.get_mut("trial").unwrap().rounds[0]);
    let mut carriers = service::Scripted::new(script).carriers(&crate::routes::projects());
    carriers.agents = std::sync::Arc::new(Repulling {
        agents: carriers.agents.clone(),
        said: std::sync::atomic::AtomicUsize::new(0),
    });
    let (running, _, handle) = running_kept(
        Box::new(store),
        dir,
        carriers,
        &trial_flow(),
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let item = json!({
        "title": "Greet the user",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Greet the user, please.", "value": null }],
    });
    assert_eq!(add_item(router, &item).await.0, StatusCode::OK);
    post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 })).await;
    pass(60_000).await;
    let page = get_json(router, "/api/v1/works/2").await;
    let merged = page["summary"]["now"]["time"].as_u64().expect("it merged");
    let commit = |sha: &str, pulls: Vec<u64>| driver::main_line::MainCommit {
        sha: sha.to_string(),
        time: merged + 1,
        author: "Ada".to_string(),
        subject: format!("Commit {sha}"),
        pulls,
    };
    // Main holds the latest pull request and not the first: the first is no merge main fails to hold.
    handle.main_line("trial", Ok(Some(lined(vec![commit("latest", vec![11])]))));
    pass(1).await;
    let system = get_json(router, "/api/v1/system").await;
    let main = &system["outsideMain"][0];
    assert_eq!(main["untold"], json!([]), "the work kept its pull requests: {system}");
    assert_eq!(main["commits"], json!([]), "{system}");
    assert_eq!(main["unreachable"], json!([]), "{system}");
    // Main holds the first and not the latest: the first is no pull request of the work, so that its commit is outside
    // the flow, and the latest is the merge main fails to hold.
    handle.main_line("trial", Ok(Some(lined(vec![commit("first", vec![10])]))));
    pass(1).await;
    let system = get_json(router, "/api/v1/system").await;
    let main = &system["outsideMain"][0];
    let shas: Vec<&str> = (main["commits"].as_array().unwrap().iter())
        .map(|c| c["sha"].as_str().unwrap())
        .collect();
    assert_eq!(shas, ["first"], "{system}");
    let pulls: Vec<u64> = (main["unreachable"].as_array().unwrap().iter())
        .map(|m| m["pull"].as_u64().unwrap())
        .collect();
    assert_eq!(pulls, [11], "{system}");
    // A span of two weeks that holds both lists counts each in the week it happened in: the commit and the merge fell in
    // the later week, none in the earlier.
    let (week, before) = (START - DAY, START - 8 * DAY);
    let weeks = get_json(router, &format!("/api/v1/system?weeks={before},{week}")).await;
    let counts = |week: &Value| {
        (
            week["outsideMain"].as_u64().unwrap(),
            week["unreachable"].as_u64().unwrap(),
        )
    };
    assert_eq!(weeks["weeks"][0]["start"], week, "{weeks}");
    assert_eq!(counts(&weeks["weeks"][0]), (1, 1), "{weeks}");
    assert_eq!(counts(&weeks["weeks"][1]), (0, 0), "{weeks}");
    assert_eq!(
        weeks["outsideMain"][0]["commits"].as_array().unwrap().len(),
        1,
        "{weeks}"
    );
    assert_eq!(
        weeks["outsideMain"][0]["unreachable"].as_array().unwrap().len(),
        1,
        "{weeks}"
    );
    // A span that begins after both cuts both lists, and no week counts what it cut.
    let after = merged + 2;
    let cut = get_json(router, &format!("/api/v1/system?weeks={after}")).await;
    assert_eq!(cut["outsideMain"][0]["commits"], json!([]), "{cut}");
    assert_eq!(cut["outsideMain"][0]["unreachable"], json!([]), "{cut}");
    assert_eq!(counts(&cut["weeks"][0]), (0, 0), "{cut}");
}

// What the works waited for, over the span and in each week: each cause in its order with how often, how long and the
// median and the longest of it; how long the calls and rounds that waited for CI took; and how many works held a slot
// and ran against the slots there were. The one work here merged, so that what it waited for is what it kept as it
// ended, told apart from a wait for a slot; the engine kept the slots from when it started, so that a week that began
// before that says it kept them only from part of it. Seconds of paused time, in one run of the engine.
#[tokio::test(start_paused = true)]
async fn the_system_says_what_the_works_waited_for_and_how_many_slots_they_held() {
    let running = merged().await;
    let router = &running.router;
    let system = get_json(router, "/api/v1/system").await;
    let waited = &system["waited"];
    let reasons: Vec<&str> = (waited["by"].as_array().unwrap().iter())
        .map(|by| by["reason"].as_str().unwrap())
        .collect();
    assert_eq!(
        reasons,
        [
            "owner",
            "items",
            "slot",
            "turn",
            "paused",
            "usageLimit",
            "offline",
            "unavailable",
            "hostLimit",
            "hostFault",
            "noRunner"
        ],
        "{waited}"
    );
    for by in waited["by"].as_array().unwrap() {
        for field in ["stops", "totalMs"] {
            assert!(by[field].is_u64(), "{field} of {by}");
        }
        // The median and the longest are told of the stops that ended, and of none where none did.
        assert_eq!(by["medianMs"].is_null(), by["stops"] == 0, "{by}");
        assert_eq!(by["longestMs"].is_null(), by["stops"] == 0, "{by}");
    }
    assert_eq!(
        waited["unseparated"],
        json!({ "stops": 0, "totalMs": 0, "medianMs": null, "longestMs": null }),
        "a work that ended now tells a wait for a slot apart from the others: {waited}"
    );
    assert_eq!(waited["uncounted"], 0, "{waited}");
    assert!(
        waited["ci"]["stops"].is_u64() && waited["ci"]["jobs"].is_u64(),
        "{waited}"
    );
    let occupancy = &waited["occupancy"];
    assert!(
        occupancy["takingPeak"].as_u64().unwrap() >= 1,
        "the work held a slot: {occupancy}"
    );
    assert!(
        occupancy["runningPeak"].as_u64().unwrap() >= 1,
        "the work ran: {occupancy}"
    );
    assert!(
        occupancy["slots"].as_u64().unwrap() >= 1,
        "the engine kept its slots: {occupancy}"
    );
    // Each week from where it begins to where the next does: the week the work ran in counts what it did, and the span
    // is told the engine kept the slots only from part of the week, which began before the engine did.
    let (week, before) = (START - DAY, START - 8 * DAY);
    let weeks = get_json(router, &format!("/api/v1/system?weeks={before},{week}")).await;
    let weeks = weeks["weeks"].as_array().unwrap();
    assert_eq!(weeks.len(), 2);
    let (latest, earlier) = (&weeks[0], &weeks[1]);
    assert_eq!(latest["start"], week);
    assert_eq!(latest["waited"]["totalMs"].as_array().unwrap().len(), 11, "{latest}");
    assert_eq!(latest["waited"]["occupancy"]["recorded"], false, "{latest}");
    assert!(
        latest["waited"]["occupancy"]["takingPeak"].as_u64().unwrap() >= 1,
        "{latest}"
    );
    assert_eq!(earlier["waited"]["totalMs"], json!(vec![0; 11]), "{earlier}");
    assert_eq!(
        earlier["waited"]["occupancy"],
        json!({ "takingAvg": 0, "takingPeak": 0, "runningAvg": 0, "runningPeak": 0, "slots": null, "recorded": false }),
        "the week before anything happened has no works and no slots kept: {earlier}"
    );
}

// The load of each day gives the slots and works of that day from the works' records, over the days of every week
// given, each counted from the week's start and the latest to now: the one day the work ran on holds what the week it is
// in holds, and the other days of both weeks hold none, whichever week they are in. Fails where a day's window is the
// week, a day of the earlier week is cut from the later week's start or is missing, or the days go on past now.
#[tokio::test(start_paused = true)]
async fn the_load_of_each_day_gives_the_slots_and_works_of_that_day_across_two_weeks() {
    let running = merged().await;
    let router = &running.router;
    let (week, before) = (START - DAY, START - 8 * DAY);
    let system = get_json(router, &format!("/api/v1/system?weeks={before},{week}")).await;
    let days = system["load"]["days"].as_array().unwrap();
    let starts: Vec<u64> = days.iter().map(|d| d["day"].as_u64().unwrap()).collect();
    // The later week has its first day and the one the work ran on, up to now; the earlier has its seven days.
    let mut expected = vec![START, week];
    expected.extend((0..7).map(|n| before + (6 - n) * DAY));
    assert_eq!(starts, expected, "{system}");
    let latest = &system["weeks"][0]["waited"]["occupancy"];
    assert!(latest["takingPeak"].as_u64().unwrap() >= 1, "{latest}");
    let ran = &days[0]["occupancy"];
    assert_eq!(ran["takingPeak"], latest["takingPeak"], "{days:?}");
    assert_eq!(ran["runningPeak"], latest["runningPeak"], "{days:?}");
    assert!(ran["slots"].as_u64().unwrap() >= 1, "{ran}");
    for day in &days[1..] {
        assert_eq!(day["occupancy"]["takingPeak"], 0, "{day}");
        assert_eq!(day["occupancy"]["runningPeak"], 0, "{day}");
        assert_eq!(day["occupancy"]["takingAvg"], 0, "{day}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_span_counts_only_what_happened_in_it() {
    let running = merged().await;
    let router = &running.router;
    let later = START + 120_000;
    let system = get_json(router, &format!("/api/v1/system?weeks={later}")).await;
    assert_eq!(system["from"], later);
    assert_eq!(system["spent"]["rounds"], 0, "{system}");
    assert_eq!(system["merged"], json!([]));
    assert_eq!(system["added"], json!([]));
    assert_eq!(system["byWork"], json!([]));
    assert_eq!(
        system["weeks"].as_array().unwrap().len(),
        1,
        "the span's one week, with nothing: {system}"
    );
    let (status, words) = refused(router, "/api/v1/system?weeks=1,yesterday").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(words.starts_with("The span cannot be read"), "{words}");
}

// The plan's returns are sent back until its run reaches its limit, and once it is let go on, its next round fails: each
// round sent back is given with why, as the work's page gives the round, and the failed one with its cause.
#[tokio::test(start_paused = true)]
async fn a_round_sent_back_is_given_with_why_and_a_round_that_failed_with_its_cause() {
    const WHY: &str = "The agent's program could not start.";
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    let plan = script.flows.get_mut("trial").unwrap();
    let mut failing = plan.rounds[0].clone();
    failing.round = 4;
    unscripted(&mut failing);
    failing.fails = Some(WHY.to_string());
    plan.rounds.push(failing);
    let running = running_scripted(Box::new(store), dir, script);
    let router = &running.router;
    greeted(router).await;
    let answer = json!({ "kind": "goOn", "halt": 2 });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &answer).await.0,
        StatusCode::NO_CONTENT
    );
    pass(2000).await;
    let system = get_json(router, &format!("/api/v1/system?weeks={}", START - DAY)).await;
    let failed = &system["failed"].as_array().unwrap()[..];
    assert_eq!(failed.len(), 1, "{system}");
    assert_eq!(failed[0]["cell"], "plan");
    assert_eq!(failed[0]["failure"], "other");
    assert_eq!(failed[0]["why"], WHY);
    assert_eq!(system["weeks"][0]["failed"], 1);
    // Each round the work's page says was given a return sent back, the latest first, with the reasons it was told.
    let page = get_json(router, "/api/v1/works/2").await;
    let mut told: Vec<Value> = (page["steps"].as_array().unwrap().iter())
        .filter(|step| step["kind"] == "run")
        .flat_map(|step| {
            (step["rounds"].as_array().unwrap().iter())
                .filter(|round| round["given"]["kind"] == "sentBack")
                .map(|round| {
                    json!({
                        "cell": step["cell"], "run": step["run"], "round": round["number"],
                        "began": round["began"], "unmet": round["given"]["unmet"],
                    })
                })
        })
        .collect();
    told.reverse();
    let sent_back: Vec<Value> = (system["sentBack"].as_array().unwrap().iter())
        .map(|r| {
            assert_eq!((&r["work"], &r["item"]), (&json!(2), &json!(2)), "{r}");
            json!({ "cell": r["cell"], "run": r["run"], "round": r["round"], "began": r["began"], "unmet": r["unmet"] })
        })
        .collect();
    assert!(sent_back.len() >= 2, "{system}");
    assert_eq!(sent_back, told, "{system}");
    for round in &sent_back {
        assert_eq!(
            round["unmet"],
            json!([{ "key": "dealt_with_nothing", "values": [] }]),
            "the plan handed in nothing and asked for nothing: {round}"
        );
    }
    assert_eq!(system["weeks"][0]["sentBack"], json!(sent_back.len()));
}

/// What every agent's round runs on, in the history below.
fn opus() -> work::RanOn {
    work::RanOn {
        program: "claude".to_string(),
        level: "2".to_string(),
        model: "opus".to_string(),
        effort: None,
        directory: None,
        account: None,
    }
}

/// The run of the work's round given to be done.
pub(super) fn round_of(driver: &driver::Driver, work: store::WorkNumber) -> decide::RunId {
    (driver.pending().into_iter())
        .find_map(|todo| match todo.effect {
            engine::Effect::Round { run, .. } if todo.work == work => Some(run),
            _ => None,
        })
        .expect("a round of the work is given")
}

/// The driver takes what happened to the work at this time.
fn happened(driver: &mut driver::Driver, at: u64, work: store::WorkNumber, event: engine::Event) {
    driver.happened(work::Time(at), work, event).unwrap();
}

/// A work of the trial flow added and let on at `at`, whose plan hands in the plan `ms` later, its one try on the
/// model having grown its context by 100 tokens over three calls and cost `usd` millionths of a dollar; the try of
/// its build, which then begins, begins on the model.
fn planned(driver: &mut driver::Driver, at: u64, ms: u64, usd: u64) -> store::WorkNumber {
    planned_in(driver, "trial", at, ms, usd)
}

/// A work as [`planned`] adds it, of an item of the project of this name.
fn planned_in(driver: &mut driver::Driver, project: &str, at: u64, ms: u64, usd: u64) -> store::WorkNumber {
    planned_on(driver, project, Some(opus()), at, ms, usd)
}

/// A work as [`planned_in`] adds it, whose rounds run on `on`; where there is none, no try of a round is recorded.
fn planned_on(
    driver: &mut driver::Driver,
    project: &str,
    on: Option<work::RanOn>,
    at: u64,
    ms: u64,
    usd: u64,
) -> store::WorkNumber {
    let work = add_trial_work(driver, project, at);
    crate::routes::open_work(driver, work::Time(at), work);
    let run = round_of(driver, work);
    if let Some(on) = &on {
        let ran = engine::Event::Ran {
            run,
            attempt: 1,
            on: on.clone(),
        };
        happened(driver, at, work, ran);
        let measures = work::Measures {
            model_calls: 3,
            added: 100,
            ..work::Measures::default()
        };
        let measured = engine::Event::Measured {
            run,
            attempt: 1,
            measures,
        };
        happened(driver, at, work, measured);
    }
    let plan = engine::Handed {
        block: decide::BlockId("plan".to_string()),
        content: "The plan.".to_string(),
        matters: true,
        value: None,
    };
    let spent = engine::Spent {
        took: engine::Took {
            usd_micros: usd,
            ..engine::Took::NOTHING
        },
        ..engine::Spent::NOTHING
    };
    let returned = engine::Event::Returned {
        run,
        came: engine::Came::hands_in(vec![plan]),
        spent,
    };
    happened(driver, at + ms, work, returned);
    if let Some(on) = on {
        let build = engine::Event::Ran {
            run: round_of(driver, work),
            attempt: 1,
            on,
        };
        happened(driver, at + ms, work, build);
    }
    work
}

pub(super) fn add_trial_work(driver: &mut driver::Driver, project: &str, at: u64) -> store::WorkNumber {
    let new = driver::NewItem {
        title: "Plan".to_string(),
        level: Some("2".to_string()),
        default_level: "2".to_string(),
        project: project.to_string(),
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
        flow: "trial".to_string(),
        writes: vec![driver::FirstWrite {
            block: decide::BlockId("request".to_string()),
            content: "Please.".to_string(),
            value: None,
        }],
        follow: false,
        under: Vec::new(),
        root: false,
    };
    let (_, work, _, _) = crate::routes::add_under_home(driver, work::Time(at), new).unwrap();
    work
}

/// A line of the history of five rounds of the cell itself.
fn history_line(value: f64) -> driver::history::Line {
    driver::history::Line {
        value,
        samples: 5,
        scope: driver::history::Scope::Cell,
    }
}

// What the System view and a work's page are given of how rounds went against the lines of their history, as the
// driver works it out from the records: here, of plans whose third cost and took far more than the two before it, and
// of the builds under way after them.
#[test]
fn what_went_past_the_lines_of_its_history_and_what_is_under_way_are_given_against_their_lines() {
    const S: u64 = 1000;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (mut driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    planned(&mut driver, START, 10 * S, 1_000);
    planned(&mut driver, START + 60 * S, 20 * S, 2_000);
    let third = planned(&mut driver, START + 120 * S, 100 * S, 50_000);
    let now = work::Time(START + 600 * S);
    let system = serde_json::to_value(web::system::System::of(&driver, now, &[]).unwrap()).unwrap();
    let line = |value: u64, samples: u64, scope: &str| json!({ "value": value, "samples": samples, "scope": scope });
    let past = system["past"].as_array().unwrap();
    assert_eq!(past.len(), 1, "{system}");
    assert_eq!(
        (&past[0]["kind"], &past[0]["work"], &past[0]["cell"], &past[0]["ended"]),
        (
            &json!("round"),
            &json!(third.0),
            &json!("plan"),
            &json!(START + 220 * S)
        )
    );
    assert_eq!(
        past[0]["judged"],
        json!({
            "cost": { "value": 50_000, "line": line(500, 2, "cell"), "past": true },
            "time": { "value": 100_000, "line": line(5_000, 2, "cell"), "past": true },
        })
    );
    // The builds under way, the oldest first: the first began with one plan behind it, too few for any line; the last
    // with three, the flow's agents' rounds giving its lines, and it has taken longer so far than they explain.
    let under_way = system["underWay"].as_array().unwrap();
    assert_eq!(under_way.len(), 3, "{system}");
    assert_eq!(under_way[0]["cell"], "build");
    assert_eq!(under_way[0]["time"], Value::Null);
    assert!(
        under_way.iter().all(|u| u.get("bounds").is_none()),
        "what the calls of a round have come to is the under-way route's, not the system's: {system}"
    );
    let last = &under_way[2];
    assert_eq!(
        (&last["kind"], &last["work"], &last["began"]),
        (&json!("round"), &json!(third.0), &json!(START + 220 * S))
    );
    assert_eq!(
        last["time"],
        json!({ "value": 380_000, "line": line(20_000, 3, "flow"), "past": true })
    );
    // What the calls of the last round have come to, as its carrier says it: a prompt of 12,000 tokens after three
    // calls, and what they cost, against a line below it. No round says anything before its carrier does.
    assert!(web::system::Going::of(&driver).is_empty());
    let lines = driver::history::Lines {
        cost: Some(history_line(200_000.0)),
        ..driver::history::Lines::default()
    };
    let says = driver::Going::of(&lines, 3, Some(12_000), Some(250_000));
    let (run, round) = (last["run"].as_u64().unwrap(), last["round"].as_u64().unwrap() as usize);
    let under = driver::Under::Round {
        run: decide::RunId(run),
        round,
    };
    assert!(driver.along(third, under, Some(driver::Along::Going(says))));
    let going = serde_json::to_value(web::system::Going::of(&driver)).unwrap();
    let figure = |value: u64, line: u64, past: bool| json!({ "value": value, "line": { "value": line, "samples": 5, "scope": "cell" }, "past": past });
    assert_eq!(
        going,
        json!([{
            "work": third.0,
            "run": run,
            "round": round,
            "context": 12_000,
            "cost": figure(250_000, 200_000, true),
        }])
    );
    // A work's page gives each of its rounds the same.
    let page = web::works::WorkPage::of(&driver, &crate::routes::levels(), third, now)
        .unwrap()
        .unwrap();
    let page = serde_json::to_value(page).unwrap();
    let plan = (page["steps"].as_array().unwrap().iter())
        .find(|step| step["kind"] == "run" && step["cell"] == "plan")
        .expect("the plan's run");
    assert_eq!(plan["rounds"][0]["judged"], past[0]["judged"]);
}

// A fork's cost counts in the System view as a keep-warm ping's does, in the total, the week it ended in and the
// work's spend, and a work whose only spend in a span is a fork is listed for that span. One work of the trial flow,
// its plan costing 1,000 millionths of a dollar and a fork of its round, long after, 7,000; the span that begins
// between them. Milliseconds.
#[test]
fn what_a_work_spent_on_a_fork_is_counted_in_the_system_view_in_its_total_its_week_and_its_work() {
    const S: u64 = 1000;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (mut driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let work = planned(&mut driver, START, 10 * S, 1_000);
    let run = driver.work(work).unwrap().work.records.rounds[0].run;
    let took = engine::Took {
        usd_micros: 7_000,
        uncached_tokens: 10,
        cached_tokens: 20,
        output_tokens: 3,
        uncounted: true,
        ..engine::Took::NOTHING
    };
    happened(
        &mut driver,
        START + 60 * S,
        work,
        engine::Event::Forked {
            payer: None,
            run,
            round: 1,
            took,
            on: None,
        },
    );
    let now = work::Time(START + 600 * S);
    let usd = |value: &Value| value["usdMicros"].as_u64().unwrap();
    let all = serde_json::to_value(web::system::System::of(&driver, now, &[]).unwrap()).unwrap();
    assert_eq!(
        (usd(&all["spent"]), &all["spent"]["rounds"]),
        (8_000, &json!(1)),
        "{all}"
    );
    assert_eq!(usd(&all["pinged"]), 0, "a fork is no ping: {all}");
    // The fork's tokens are not all known, which each sum that holds it says.
    for spent in [&all["spent"], &all["byWork"][0]["spent"]] {
        assert_eq!(spent["uncounted"], json!(1), "{all}");
    }
    assert_eq!(usd(&all["byWork"][0]["spent"]), 8_000, "{all}");
    // The span that begins after the plan ended holds the fork alone: its spend, no round, and its work listed.
    let span = [START + 30 * S];
    let late = serde_json::to_value(web::system::System::of(&driver, now, &span).unwrap()).unwrap();
    assert_eq!(
        (usd(&late["spent"]), &late["spent"]["rounds"]),
        (7_000, &json!(0)),
        "{late}"
    );
    assert_eq!(late["byWork"].as_array().unwrap().len(), 1, "{late}");
    assert_eq!(usd(&late["byWork"][0]["spent"]), 7_000, "{late}");
    assert_eq!(usd(&late["weeks"][0]["spent"]), 7_000, "{late}");
    assert_eq!(usd(&late["weeks"][0]["pinged"]), 0, "{late}");
    // The work's page, which the list of the works reads its Cost from, counts the fork in what the work spent and
    // gives it apart, in no round.
    let page = web::works::WorkPage::of(&driver, &crate::routes::levels(), work, now)
        .unwrap()
        .unwrap();
    let page = serde_json::to_value(page).unwrap();
    let summary = &page["summary"];
    assert_eq!(usd(&summary["spent"]), 8_000, "{summary}");
    assert_eq!(summary["spent"]["rounds"], all["spent"]["rounds"], "{summary}");
    assert_eq!(
        (usd(&summary["forked"]), &summary["forked"]["rounds"]),
        (7_000, &json!(1)),
        "{summary}"
    );
    assert_eq!(usd(&summary["pinged"]), 0, "{summary}");
    assert_eq!(summary["spent"]["uncounted"], json!(1), "{summary}");
    assert_eq!(summary["forked"]["uncounted"], json!(1), "{summary}");
    // A fork the work asks of another work's round is counted in what it spent, and not in the other's.
    let other = planned(&mut driver, START + 700 * S, 10 * S, 2_000);
    let run = driver.work(other).unwrap().work.records.rounds[0].run;
    happened(
        &mut driver,
        START + 800 * S,
        other,
        engine::Event::Forked {
            payer: Some(work.0),
            run,
            round: 1,
            took: engine::Took {
                usd_micros: 5_000,
                uncounted: true,
                ..engine::Took::NOTHING
            },
            on: None,
        },
    );
    let now = work::Time(START + 900 * S);
    let all = serde_json::to_value(web::system::System::of(&driver, now, &[]).unwrap()).unwrap();
    assert_eq!(usd(&all["spent"]), 15_000, "{all}");
    assert_eq!(all["spent"]["uncounted"], json!(2), "{all}");
    let by_work: Vec<u64> = (all["byWork"].as_array().unwrap().iter())
        .map(|row| usd(&row["spent"]))
        .collect();
    assert_eq!(by_work, [13_000, 2_000], "{all}");
    for (work, spent, forked) in [(work, 13_000, 12_000), (other, 2_000, 0)] {
        let page = web::works::WorkPage::of(&driver, &crate::routes::levels(), work, now)
            .unwrap()
            .unwrap();
        let summary = &serde_json::to_value(page).unwrap()["summary"];
        assert_eq!(
            (usd(&summary["spent"]), usd(&summary["forked"])),
            (spent, forked),
            "{summary}"
        );
        // The fork it pays for has tokens not all counted, as its own has: the work whose round was forked has none.
        // The page leaves the count out where there is none.
        let uncounted = if forked > 0 { json!(2) } else { Value::Null };
        assert_eq!(summary["spent"]["uncounted"], uncounted, "{summary}");
    }
}

// What the charts are given of each charge and each agent's round: whether its tokens are all counted. A plan that is,
// its build that fails with some not known, and a fork with some not known. Fails where the engine's page leaves the
// mark out of either list. Milliseconds.
#[tokio::test(start_paused = true)]
async fn the_charts_are_given_which_tokens_are_not_all_counted() {
    const S: u64 = 1000;
    let at = START - 3600 * S;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let store = crate::routes::with_account_in_use(Store::open(&path).unwrap(), "claude");
    let (mut driver, _) = driver::Driver::open(
        Box::new(store),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(at),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let work = planned(&mut driver, at, 10 * S, 1_000);
    let run = driver.work(work).unwrap().work.records.rounds[0].run;
    let took = engine::Took {
        usd_micros: 7_000,
        uncached_tokens: 10,
        uncounted: true,
        ..engine::Took::NOTHING
    };
    let build = engine::Event::Failed {
        run: round_of(&driver, work),
        why: "It failed.".to_string(),
        failure: decide::run::Failure::Other,
        resets: None,
        hindrance: None,
        spent: engine::Spent {
            took,
            ..engine::Spent::NOTHING
        },
        stopped_after_ms: None,
    };
    happened(&mut driver, at + 30 * S, work, build);
    happened(
        &mut driver,
        at + 60 * S,
        work,
        engine::Event::Forked {
            payer: None,
            run,
            round: 1,
            took,
            on: None,
        },
    );
    drop(driver);
    let running = crate::routes::running_on(Box::new(Store::open(&path).unwrap()), dir);
    let route = format!("/api/v1/system/charts?from={at}&before={}", at + 600 * S);
    let page = get_json(&running.router, &route).await;
    let series = &page["works"][0];
    let column = |list: &str, n: usize| -> Vec<Value> {
        (series[list].as_array().unwrap().iter())
            .map(|row| row[n].clone())
            .collect()
    };
    // A charge's fifth column is its rounds, none for a fork, and its eighth the calls not all counted.
    let mut charges: Vec<(u64, u64)> = (column("charges", 4).iter().zip(column("charges", 7)))
        .map(|(rounds, uncounted)| (rounds.as_u64().unwrap(), uncounted.as_u64().unwrap()))
        .collect();
    charges.sort_unstable();
    assert_eq!(charges, [(0, 1), (1, 0), (1, 1)], "{page}");
    assert_eq!(column("agents", 8), [json!(true), json!(false)], "{page}");
}

// The usage by kind counts what the system view spent, each round and fork once: the fork a work asks of another
// work's round is in the payer's alone. Plans of 1,000 and 2,000 millionths of a dollar, a fork of the first costing
// 7,000 and one it asks of the second's round costing 5,000. The system view is the reference, over the whole and over
// spans that begin among the records.
#[test]
fn the_usage_counts_each_round_and_fork_once_and_adds_up_to_the_span() {
    const S: u64 = 1000;
    let mut driver = usage_driver();
    let first = planned(&mut driver, START, 10 * S, 1_000);
    let other = planned(&mut driver, START + 100 * S, 10 * S, 2_000);
    for (at, work, round_of, payer, usd) in [
        (200, first, first, None, 7_000),
        (300, other, other, Some(first.0), 5_000),
    ] {
        let run = driver.work(round_of).unwrap().work.records.rounds[0].run;
        happened(
            &mut driver,
            START + at * S,
            work,
            engine::Event::Forked {
                payer,
                run,
                round: 1,
                took: engine::Took {
                    usd_micros: usd,
                    ..engine::Took::NOTHING
                },
                on: None,
            },
        );
    }
    let ping = engine::Event::Pinged {
        line: "engineer".to_string(),
        session: 0,
        spent: work::Spent {
            took: engine::Took {
                usd_micros: 400,
                ..engine::Took::NOTHING
            },
            ..work::Spent::NOTHING
        },
        failed: None,
        on: None,
    };
    happened(&mut driver, START + 400 * S, first, ping);
    let now = work::Time(START + 900 * S);
    let all = web::system::System::of(&driver, now, &[]).unwrap();
    let grouped = |by: &str| {
        let asked = web::system::usage::UsageAsked {
            from: 0,
            by: by.to_string(),
            limit: 9,
        };
        web::system::usage::of(&driver, now, &asked, &Default::default()).unwrap()
    };
    // However they are grouped, the rows count each of the five calls once and add up to what the span did.
    for by in web::system::usage::KEYS {
        let usage = grouped(by);
        let count: usize = usage.rows.iter().map(|row| row.stats.count).sum();
        let usd: u64 = usage.rows.iter().map(|row| row.stats.usd_micros).sum();
        assert_eq!(
            (count, usd, usage.total.usd_micros),
            (5, all.spent.usd_micros, all.spent.usd_micros),
            "{by}"
        );
    }
    let usage = grouped("kind");
    let of = |kind: &str| {
        (usage.rows.iter())
            .find(|row| row.key == [Some(kind.to_string())])
            .map(|row| (row.stats.count, row.stats.usd_micros))
    };
    assert_eq!(
        (of("round"), of("ping"), of("fork")),
        (Some((2, 3_000)), Some((1, 400)), Some((2, 12_000)))
    );
    // Over a span that begins at, just before or just after each round's end, fork and ping, the usage adds up to
    // what the system view spent over the same span.
    let mut seen = std::collections::BTreeSet::new();
    for at in [0, 10, 110, 200, 300, 400, 500] {
        for from in [START + at * S - 1, START + at * S, START + at * S + 1] {
            let all = web::system::System::of(&driver, now, &[from]).unwrap();
            let asked = web::system::usage::UsageAsked {
                from,
                by: "kind".to_string(),
                limit: 9,
            };
            let usage = web::system::usage::of(&driver, now, &asked, &Default::default()).unwrap();
            assert_eq!(usage.total.usd_micros, all.spent.usd_micros, "from {from}");
            seen.insert(usage.total.usd_micros);
        }
    }
    // The boundaries told the spans apart, from all of it to none of it.
    assert_eq!(
        seen.into_iter().collect::<Vec<_>>(),
        [0, 400, 5_400, 12_400, 14_400, 15_400]
    );
}

/// A driver over a new store in memory, so that the test waits on no disk, with the trial flow and the account in use.
fn usage_driver() -> driver::Driver {
    let store = Store::in_memory().unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    driver
}

// What the usage gives by each key, and what the windows and both routes give, from records whose every count of tokens
// differs, so that a column taken for another or a key passed over changes a number. A round of a work of `trial` under
// the account `in-use`, one of `other` under none, a round with no try and nothing spent; a ping of the first on the
// account a day later, a fork of the first on another program, and a fork the first asks of the second's round, whose
// spend is the first's: its project and the forked round's cell. Milliseconds.
#[tokio::test(start_paused = true)]
async fn the_usage_and_the_windows_give_each_groups_calls_and_tokens() {
    use store::{AccountReading, Storage};
    const S: u64 = 1000;
    const WEEK: u64 = 7 * DAY;
    let dir = crate::routes::look::in_memory_dir();
    let path = dir.path().join("store.sqlite");
    let mut store = crate::routes::with_account_in_use(Store::open(&path).unwrap(), "claude");
    let read = |time: u64, resets: u64, used: f64| AccountReading {
        account: "in-use".to_string(),
        window: "weekly".to_string(),
        time: work::Time(time),
        utilization: Some(used),
        resets: Some(work::Time(resets)),
        length: Some(WEEK),
        refused: false,
    };
    store
        .keep_account_readings(&[
            read(START, START + WEEK, 0.25),
            read(START + WEEK + DAY, START + 2 * WEEK, 0.5),
        ])
        .unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (mut driver, _) = driver::Driver::open(
        Box::new(store),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let under = work::RanOn {
        account: Some("in-use".to_string()),
        ..opus()
    };
    let first = planned_on(&mut driver, "trial", Some(under), START, 10 * S, 1_000);
    let other = planned_in(&mut driver, "other", START + 100 * S, 10 * S, 2_000);
    planned_on(&mut driver, "trial", None, START + 150 * S, 10 * S, 0);
    let ran_as = |program: &str, model: &str, account: Option<&str>| {
        Some(work::RanAs {
            program: program.to_string(),
            model: model.to_string(),
            account: account.map(str::to_string),
        })
    };
    let ping = engine::Event::Pinged {
        line: "engineer".to_string(),
        session: 0,
        spent: work::Spent {
            took: engine::Took {
                usd_micros: 400,
                uncached_tokens: 100,
                cache_written_tokens: Some(60),
                cache_written_long_tokens: Some(40),
                cached_tokens: 1_000,
                output_tokens: 7,
                ..engine::Took::NOTHING
            },
            ..work::Spent::NOTHING
        },
        failed: None,
        on: ran_as("claude", "opus", Some("in-use")),
    };
    let forked = |payer, run, took, on| engine::Event::Forked {
        payer,
        run,
        round: 1,
        took,
        on,
    };
    let run = driver.work(first).unwrap().work.records.rounds[0].run;
    let own = engine::Took {
        usd_micros: 7_000,
        uncached_tokens: 200,
        cache_written_tokens: Some(30),
        cached_tokens: 2_000,
        output_tokens: 11,
        ..engine::Took::NOTHING
    };
    happened(
        &mut driver,
        START + 200 * S,
        first,
        forked(None, run, own, ran_as("codex", "gpt", None)),
    );
    let run = driver.work(other).unwrap().work.records.rounds[0].run;
    let paid = engine::Took {
        usd_micros: 5_000,
        unpriced: true,
        uncached_tokens: 50,
        cached_tokens: 500,
        output_tokens: 5,
        ..engine::Took::NOTHING
    };
    happened(
        &mut driver,
        START + 300 * S,
        other,
        forked(Some(first.0), run, paid, None),
    );
    happened(&mut driver, START + DAY + 400 * S, first, ping);
    let now = work::Time(START + 2 * DAY);
    let grouped = |by: &str| {
        let asked = web::system::usage::UsageAsked {
            from: 0,
            by: by.to_string(),
            limit: 9,
        };
        web::system::usage::of(&driver, now, &asked, &Default::default()).unwrap()
    };

    let usage = grouped("kind");
    let total = &usage.total;
    let spent = web::system::System::of(&driver, now, &[]).unwrap().spent;
    assert_eq!(
        (total.count, total.usd_micros, total.input_tokens),
        (5, spent.usd_micros, spent.input_tokens)
    );
    assert_eq!(
        (total.write_5m_tokens, total.write_1h_tokens, total.write_unknown_tokens),
        (20, 40, 30)
    );
    assert_eq!(
        total.write_5m_tokens + total.write_1h_tokens + total.write_unknown_tokens,
        spent.cache_written_tokens
    );
    assert_eq!(
        (total.unsplit_tokens, total.cached_tokens, total.output_tokens),
        (spent.unsplit_tokens, spent.cached_tokens, spent.output_tokens)
    );
    assert_eq!(
        (
            total.input_tokens,
            total.unsplit_tokens,
            total.cached_tokens,
            total.output_tokens
        ),
        (210, 50, 3_500, 23)
    );
    assert_eq!(
        (total.unpriced, total.cost_without_tokens, usage.empty_rounds),
        (1, 2, 1)
    );

    let rows = |by: &str| -> Vec<(Option<String>, usize, u64)> {
        let mut rows: Vec<_> = (grouped(by).rows.into_iter())
            .map(|row| (row.key[0].clone(), row.stats.count, row.stats.usd_micros))
            .collect();
        rows.sort();
        rows
    };
    let some = |key: &str, count, usd| (Some(key.to_string()), count, usd);
    assert_eq!(
        rows("kind"),
        [some("fork", 2, 12_000), some("ping", 1, 400), some("round", 2, 3_000)]
    );
    assert_eq!(rows("account"), [(None, 3, 14_000), some("in-use", 2, 1_400)]);
    assert_eq!(
        rows("program"),
        [(None, 1, 5_000), some("claude", 3, 3_400), some("codex", 1, 7_000)]
    );
    assert_eq!(
        rows("model"),
        [(None, 1, 5_000), some("gpt", 1, 7_000), some("opus", 3, 3_400)]
    );
    assert_eq!(rows("project"), [some("other", 1, 2_000), some("trial", 4, 13_400)]);
    // The paid fork is of the forked round's cell, and a ping of none.
    assert_eq!(rows("cell"), [(None, 1, 400), some("trial/plan", 4, 15_000)]);
    // By day the latest day comes first, whatever it cost.
    let days: Vec<_> = (grouped("day").rows.iter())
        .map(|row| (row.key[0].clone(), row.stats.count))
        .collect();
    assert_eq!(
        days,
        [(Some("2026-11-11".to_string()), 1), (Some("2026-11-10".to_string()), 4)]
    );

    drop(driver);
    let running = crate::routes::running_on(Box::new(Store::open(&path).unwrap()), dir);
    let usage = get_json(&running.router, "/api/v1/system/usage?from=0&by=kind&limit=1").await;
    assert_eq!(usage["rows"].as_array().unwrap().len(), 1, "{usage}");
    assert_eq!(
        (&usage["rows"][0]["key"], &usage["left_out"], &usage["total"]["count"]),
        (&json!(["fork"]), &json!(2), &json!(5)),
        "the dearest alone, the total of every row: {usage}"
    );
    let (status, _, _) = crate::routes::ask(
        &running.router,
        axum::http::Method::GET,
        "/api/v1/system/usage?from=0&by=colour&limit=1",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let windows = get_json(&running.router, "/api/v1/system/windows?from=0&account=in-use&limit=9").await;
    let rows = windows["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{windows}");
    // The latest first: the second week, in which nothing was called, then the first, with its round and its ping.
    let of = |row: &Value| {
        ["start", "rounds", "pings", "forks", "cached_tokens", "output_tokens"].map(|key| row[key].as_u64().unwrap())
    };
    assert_eq!(of(&rows[0]), [START + WEEK, 0, 0, 0, 0, 0], "{windows}");
    assert_eq!(of(&rows[1]), [START, 1, 1, 0, 1_000, 7], "{windows}");
    assert_eq!(rows[1]["highest"], json!(0.25), "{windows}");
    let one = get_json(&running.router, "/api/v1/system/windows?from=0&limit=1").await;
    assert_eq!(
        (one["rows"].as_array().unwrap().len(), &one["left_out"]),
        (1, &json!(1)),
        "{one}"
    );
    let (status, _, body) = crate::routes::ask(
        &running.router,
        axum::http::Method::GET,
        "/api/v1/system/windows?from=0&account=nobody&limit=9",
    )
    .await;
    let body = String::from_utf8_lossy(&body);
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(body.contains("No account of the name"), "{body}");
}

// What the System view is given by project: what each work's rounds, keep-warm pings and forks of the span took, added
// to the project of the work's item, the costliest first, so that the projects together took what the span did. Two
// plans of the project `trial`, costing 1,000 and 2,000 millionths of a dollar, one of `other`, costing 50,000, and a
// fork of the first, long after them, costing 7,000; over all time, and over the span that begins after the plans
// ended, which holds the fork alone. Milliseconds.
#[test]
fn what_the_span_spent_is_given_by_the_project_of_each_work_and_adds_up_to_the_span() {
    const S: u64 = 1000;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (mut driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let first = planned_in(&mut driver, "trial", START, 10 * S, 1_000);
    planned_in(&mut driver, "trial", START + 60 * S, 10 * S, 2_000);
    planned_in(&mut driver, "other", START + 120 * S, 10 * S, 50_000);
    let run = driver.work(first).unwrap().work.records.rounds[0].run;
    let took = engine::Took {
        usd_micros: 7_000,
        uncached_tokens: 10,
        cached_tokens: 20,
        output_tokens: 3,
        ..engine::Took::NOTHING
    };
    happened(
        &mut driver,
        START + 300 * S,
        first,
        engine::Event::Forked {
            payer: None,
            run,
            round: 1,
            took,
            on: None,
        },
    );
    let now = work::Time(START + 600 * S);
    let by_project = |system: &Value| -> Vec<(Value, u64, u64)> {
        (system["byProject"].as_array().unwrap().iter())
            .map(|p| {
                let spent = &p["spent"];
                (
                    p["project"].clone(),
                    spent["usdMicros"].as_u64().unwrap(),
                    spent["rounds"].as_u64().unwrap(),
                )
            })
            .collect()
    };
    // Each measure of what the projects took, added up.
    let summed = |system: &Value| -> Value {
        let mut sum = serde_json::Map::new();
        for project in system["byProject"].as_array().unwrap() {
            for (key, value) in project["spent"].as_object().unwrap() {
                let before = sum.get(key).and_then(Value::as_u64).unwrap_or(0);
                sum.insert(key.clone(), json!(before + value.as_u64().unwrap()));
            }
        }
        Value::Object(sum)
    };
    let all = serde_json::to_value(web::system::System::of(&driver, now, &[]).unwrap()).unwrap();
    assert_eq!(
        by_project(&all),
        [(json!("other"), 50_000, 1), (json!("trial"), 10_000, 2)],
        "{all}"
    );
    assert_eq!(
        summed(&all),
        all["spent"],
        "the projects together took what the span did: {all}"
    );
    // The span that begins after the plans ended holds the fork alone, of the project `trial`, in no round.
    let span = [START + 200 * S];
    let late = serde_json::to_value(web::system::System::of(&driver, now, &span).unwrap()).unwrap();
    assert_eq!(by_project(&late), [(json!("trial"), 7_000, 0)], "{late}");
    assert_eq!(summed(&late), late["spent"], "{late}");
}

// What the System view is given by the level a round ran at: what the rounds of the span that ran at each level took, the
// levels in the order the engine keeps them in (`10` after `2`), and nothing of a round that recorded no level. Three
// plans, at levels 2, 1 and 10, costing 1,000, 50,000 and 400 millionths of a dollar, and a fourth whose round recorded no
// try, costing 70,000; over all time, and over the span that begins after the first plan ended. Milliseconds.
#[test]
fn what_the_span_spent_is_given_by_the_level_its_rounds_ran_at_in_the_engines_order() {
    const S: u64 = 1000;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (mut driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let at_level = |level: &str| work::RanOn {
        level: level.to_string(),
        ..opus()
    };
    planned_on(&mut driver, "trial", Some(at_level("2")), START, 10 * S, 1_000);
    planned_on(
        &mut driver,
        "trial",
        Some(at_level("1")),
        START + 60 * S,
        10 * S,
        50_000,
    );
    planned_on(&mut driver, "trial", Some(at_level("10")), START + 120 * S, 10 * S, 400);
    // A round no try of which was recorded took 70,000, and is at no level.
    planned_on(&mut driver, "trial", None, START + 180 * S, 10 * S, 70_000);
    let now = work::Time(START + 600 * S);
    let by_level = |system: &Value| -> Vec<(String, u64, u64)> {
        (system["byLevel"].as_array().unwrap().iter())
            .map(|l| {
                (
                    l["level"].as_str().unwrap().to_string(),
                    l["spent"]["usdMicros"].as_u64().unwrap(),
                    l["spent"]["rounds"].as_u64().unwrap(),
                )
            })
            .collect()
    };
    let all = serde_json::to_value(web::system::System::of(&driver, now, &[]).unwrap()).unwrap();
    assert_eq!(
        by_level(&all),
        [
            ("1".to_string(), 50_000, 1),
            ("2".to_string(), 1_000, 1),
            ("10".to_string(), 400, 1)
        ],
        "{all}"
    );
    let span = [START + 30 * S];
    let late = serde_json::to_value(web::system::System::of(&driver, now, &span).unwrap()).unwrap();
    assert_eq!(
        by_level(&late),
        [("1".to_string(), 50_000, 1), ("10".to_string(), 400, 1)],
        "{late}"
    );
}

/// A work of the trial flow added and let on at `at`, whose plan asks for a tool at once and has the result, of this
/// many bytes, two seconds later: the call, the work it is of, and when it had its result.
fn answered(driver: &mut driver::Driver, at: u64, bytes: usize) -> (store::WorkNumber, decide::HaltId, u64) {
    let (work, call) = asking(driver, at);
    let done = at + 2_000;
    let result = "x".repeat(bytes);
    happened(driver, done, work, engine::Event::Done { halt: call, result });
    (work, call, done)
}

/// A work of the trial flow added and let on at `at`, whose plan asks for a tool at once: the work, and the call, which
/// has no result yet.
fn asking(driver: &mut driver::Driver, at: u64) -> (store::WorkNumber, decide::HaltId) {
    let ask = engine::Ask::Tool {
        name: "search".to_string(),
        input: "what search is run on".to_string(),
    };
    asking_for(driver, at, "Please.", ask)
}

/// A work as [`asking`] adds it, whose request is this text and whose plan asks for this.
fn asking_for(
    driver: &mut driver::Driver,
    at: u64,
    request: &str,
    ask: engine::Ask,
) -> (store::WorkNumber, decide::HaltId) {
    let new = driver::NewItem {
        title: "Ask".to_string(),
        level: Some("2".to_string()),
        default_level: "2".to_string(),
        project: "trial".to_string(),
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
        flow: "trial".to_string(),
        writes: vec![driver::FirstWrite {
            block: decide::BlockId("request".to_string()),
            content: request.to_string(),
            value: None,
        }],
        follow: false,
        under: Vec::new(),
        root: false,
    };
    let (_, work, _, _) = crate::routes::add_under_home(driver, work::Time(at), new).unwrap();
    crate::routes::open_work(driver, work::Time(at), work);
    let run = round_of(driver, work);
    let ran = engine::Event::Ran {
        run,
        attempt: 1,
        on: opus(),
    };
    happened(driver, at, work, ran);
    let returned = engine::Event::Returned {
        run,
        came: engine::Came::asks(vec![ask]),
        spent: engine::Spent::NOTHING,
    };
    happened(driver, at, work, returned);
    let call = (driver.pending().into_iter())
        .find_map(|todo| match todo.effect {
            engine::Effect::Halt { halt: call, .. } if todo.work == work => Some(call),
            _ => None,
        })
        .expect("the tool is called");
    (work, call)
}

// What the System view and a work's page are given of how the results of calls of a tool went against the line of
// their sizes: here, of searches that took as long as one another, whose third returned far more than the two before
// it, and a fourth that returned less than the line.
#[test]
fn a_call_past_its_line_by_the_size_of_its_result_alone_is_given_with_its_size_against_its_line() {
    const S: u64 = 1000;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (mut driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    answered(&mut driver, START, 5_000);
    answered(&mut driver, START + 60 * S, 10_000);
    let (third, call, done) = answered(&mut driver, START + 120 * S, 60_000);
    answered(&mut driver, START + 180 * S, 5_000);
    let now = work::Time(START + 600 * S);
    let system = serde_json::to_value(web::system::System::of(&driver, now, &[]).unwrap()).unwrap();
    let line = |value: u64, samples: u64| json!({ "value": value, "samples": samples, "scope": "tool" });
    let past = system["past"].as_array().unwrap();
    assert_eq!(past.len(), 1, "{system}");
    assert_eq!(
        (
            &past[0]["kind"],
            &past[0]["work"],
            &past[0]["call"],
            &past[0]["tool"],
            &past[0]["done"]
        ),
        (
            &json!("call"),
            &json!(third.0),
            &json!(call.0),
            &json!("search"),
            &json!(done)
        )
    );
    assert_eq!(
        past[0]["size"],
        json!({ "value": 60_000, "line": line(2_500, 2), "past": true })
    );
    assert_eq!(
        past[0]["time"],
        json!({ "value": 2_000, "line": line(2_000, 2), "past": false }),
        "it took as long as the calls before it"
    );
    // A work's page gives the call the same.
    let page = web::works::WorkPage::of(&driver, &crate::routes::levels(), third, now)
        .unwrap()
        .unwrap();
    let page = serde_json::to_value(page).unwrap();
    let row = (page["steps"].as_array().unwrap().iter())
        .filter(|step| step["kind"] == "run")
        .flat_map(|step| step["halts"].as_array().unwrap().iter())
        .find(|row| row["halt"] == call.0)
        .expect("the call's row");
    assert_eq!(row["size"], past[0]["size"]);
}

/// A work as [`answered`] adds it, whose request is this many bytes and whose plan asks the tool `version` for it and
/// is given it: the work, the call, and the request.
fn given_its_request(
    driver: &mut driver::Driver,
    at: u64,
    bytes: usize,
) -> (store::WorkNumber, decide::HaltId, String) {
    let request = "x".repeat(bytes);
    let ask = engine::Ask::Tool {
        name: work::VERSION.to_string(),
        input: r#"{"block": "request", "version": 1}"#.to_string(),
    };
    let (work, call) = asking_for(driver, at, &request, ask);
    let kept = driver.work(work).unwrap();
    let written = (kept.work.contents.keys())
        .find(|(block, _)| block.as_str() == "request")
        .map(|(_, written)| *written)
        .expect("the request is kept");
    let result = work::Gave::Version {
        block: decide::BlockId("request".to_string()),
        at: written,
    }
    .kept();
    happened(driver, at + 2_000, work, engine::Event::Done { halt: call, result });
    (work, call, request)
}

// The result of a call of `version` is shown on the call's page, counted in its row's characters and judged by its
// size as the content of the version it gave, not what the records keep in the content's place: here of calls as the
// test above makes them, each giving its work's request. Fails where any of them reads the result as kept, whose
// sizes are all alike.
#[test]
fn a_result_of_version_is_shown_counted_and_judged_as_the_content_of_the_version_it_gave() {
    const S: u64 = 1000;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (mut driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    given_its_request(&mut driver, START, 5_000);
    given_its_request(&mut driver, START + 60 * S, 10_000);
    let (third, call, request) = given_its_request(&mut driver, START + 120 * S, 60_000);
    given_its_request(&mut driver, START + 180 * S, 5_000);
    let now = work::Time(START + 600 * S);
    let system = serde_json::to_value(web::system::System::of(&driver, now, &[]).unwrap()).unwrap();
    let past = system["past"].as_array().unwrap();
    assert_eq!(past.len(), 1, "{system}");
    assert_eq!(
        (&past[0]["work"], &past[0]["call"], &past[0]["tool"]),
        (&json!(third.0), &json!(call.0), &json!("version"))
    );
    assert_eq!(past[0]["size"]["value"], json!(60_000), "{system}");
    let page = web::works::WorkPage::of(&driver, &crate::routes::levels(), third, now)
        .unwrap()
        .unwrap();
    let page = serde_json::to_value(page).unwrap();
    let row = (page["steps"].as_array().unwrap().iter())
        .filter(|step| step["kind"] == "run")
        .flat_map(|step| step["halts"].as_array().unwrap().iter())
        .find(|row| row["halt"] == call.0)
        .expect("the call's row");
    assert_eq!((&row["chars"], &row["size"]), (&json!(60_000), &past[0]["size"]));
    let shown = web::works::HaltPage::of(&driver, third, call.0).unwrap().unwrap();
    assert_eq!(shown.result, Some(request));
}

// While a stop of the engine stands, the engine's state gives it, a work that would begin a round says it waits for
// the engine to start again, and the System view gives each round under way how much longer it is expected to take,
// with the engine's expected end, the latest of them: here two builds are under way, of which no build ever ended.
// The first, fifty seconds in, has taken longer than any round of the flow had when it began, the plan's ten
// seconds; the second, ten seconds in, has twenty to go by the one plan, of thirty seconds, that took longer then; so
// the engine is expected to end once a round longer than any before has. Before the stop no stop is given, and the
// rests are. A few milliseconds; the one test of the stop as the pages are given it.
#[test]
fn a_stop_is_given_with_the_rests_of_what_is_under_way_and_holds_a_work_that_would_begin_a_round() {
    const S: u64 = 1000;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (mut driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let first = planned(&mut driver, START, 10 * S, 1_000);
    let second = planned(&mut driver, START + 20 * S, 30 * S, 1_000);
    let now = work::Time(START + 60 * S);
    let before = serde_json::to_value(web::system::System::of(&driver, now, &[]).unwrap()).unwrap();
    assert_eq!(before["stopping"], Value::Null, "{before}");
    let rests: Vec<&Value> = before["underWay"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| &u["rest"])
        .collect();
    assert_eq!(
        rests,
        [
            &json!({ "kind": "longer" }),
            &json!({ "kind": "expected", "ms": 20_000 })
        ]
    );

    driver
        .ask_to_stop(work::Time(START + 52 * S), false, store::OnRestart::Held)
        .unwrap();
    let engine = serde_json::to_value(web::works::Engine::of(&driver)).unwrap();
    assert_eq!(
        engine["stopping"],
        json!({ "since": START + 52 * S, "atOnce": false, "works": "Held" })
    );
    let new = driver::NewItem {
        title: "Plan".to_string(),
        level: Some("2".to_string()),
        default_level: "2".to_string(),
        project: "trial".to_string(),
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
        flow: "trial".to_string(),
        writes: vec![driver::FirstWrite {
            block: decide::BlockId("request".to_string()),
            content: "Please.".to_string(),
            value: None,
        }],
        follow: false,
        under: Vec::new(),
        root: false,
    };
    let (_, held, _, _) = crate::routes::add_under_home(&mut driver, work::Time(START + 55 * S), new).unwrap();
    let todos = crate::routes::open_work(&mut driver, work::Time(START + 55 * S), held);
    assert!(
        !todos
            .iter()
            .any(|todo| matches!(todo.effect, engine::Effect::Round { .. })),
        "no round begins while a stop stands: {todos:?}"
    );
    let page = web::works::WorkPage::of(&driver, &crate::routes::levels(), held, now)
        .unwrap()
        .unwrap();
    let page = serde_json::to_value(page).unwrap();
    assert_eq!(
        page["summary"]["now"],
        json!({ "kind": "waits", "at": "plan", "on": [{ "kind": "stopping", "since": START + 52 * S }] })
    );

    let system = serde_json::to_value(web::system::System::of(&driver, now, &[]).unwrap()).unwrap();
    let works: Vec<&Value> = system["underWay"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| &u["work"])
        .collect();
    assert_eq!(works, [&json!(first.0), &json!(second.0)]);
    assert_eq!(
        system["stopping"],
        json!({ "since": START + 52 * S, "atOnce": false, "rest": { "kind": "longer" } })
    );
    assert!(!driver.may_end(), "two rounds are under way");
}

// What a program run for a work left running in its group as it ended, which its carrier stopped, is kept by the store
// and given in the System view, the latest first, with which program it was: here a try of the build's round, with the
// cell it belongs to, a keep-warm ping of the engineer's session, a fork of the build's round, and the check a call of
// the plan's ran, with its tool; once the driver is opened again on the store. One that names no round under way, a
// fork of a round that never began, a call never made or a call that has its result is refused. A few milliseconds; the one test of the count from its event to what the
// page and `wf-agents system` read.
#[test]
fn what_a_program_left_running_is_kept_and_given_in_the_system_view() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let open = |at: u64| {
        let flow = flow::compile(
            &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
            &crate::routes::trial_has(&flow::Source::default()),
        )
        .unwrap();
        let store = Store::open(&path).unwrap();
        driver::Driver::open(
            Box::new(store),
            vec![flow, repo_flows::home(), repo_flows::deliver()],
            crate::routes::project_slots(10),
            None,
            work::Time(at),
            driver::Launch::new("test", &["claude"]),
        )
        .unwrap()
        .0
    };
    let mut driver = open(START);
    let work = planned(&mut driver, START, 10_000, 1_000);
    let build = driver.work(work).unwrap().work.records.started.last().unwrap().run;
    let try_of = |round: usize| work::Left::Try {
        run: build,
        round,
        attempt: 1,
    };
    let left = engine::Event::LeftBehind {
        of: try_of(1),
        processes: 2,
    };
    happened(&mut driver, START + 12_000, work, left);
    let ping = work::Left::Ping {
        line: "engineer".to_string(),
        session: 0,
    };
    let pinged = engine::Event::LeftBehind { of: ping, processes: 1 };
    happened(&mut driver, START + 13_000, work, pinged);
    let fork_of = |round: usize| engine::Event::LeftBehind {
        of: work::Left::Fork { run: build, round },
        processes: 4,
    };
    happened(&mut driver, START + 13_500, work, fork_of(1));
    assert!(
        matches!(
            driver.happened(work::Time(START + 13_600), work, fork_of(2)),
            Err(driver::Failed::Refused {
                refused: engine::Refused::NoSuchRound { run, round: 2 },
                ..
            }) if run == build
        ),
        "a fork of a round that never began is refused"
    );
    let not_under_way = engine::Event::LeftBehind {
        of: try_of(2),
        processes: 1,
    };
    assert!(
        driver
            .happened(work::Time(START + 14_000), work, not_under_way)
            .is_err(),
        "a try of a round not under way is refused"
    );
    // The check a call ran is counted while the call has no result; of a call never made, or one that has its result,
    // it is refused.
    let (asked, call) = asking(&mut driver, START + 15_000);
    let of_call = |call| engine::Event::LeftBehind {
        of: work::Left::Call { call },
        processes: 3,
    };
    happened(&mut driver, START + 16_000, asked, of_call(call));
    let refused = |driver: &mut driver::Driver, at: u64, event| match driver.happened(work::Time(at), asked, event) {
        Err(driver::Failed::Refused { refused, .. }) => refused,
        other => panic!("not refused: {other:?}"),
    };
    let never = decide::HaltId(call.0 + 100);
    assert!(matches!(
        refused(&mut driver, START + 17_000, of_call(never)),
        engine::Refused::NoSuchHalt(c) if c == never
    ));
    let done = engine::Event::Done {
        halt: call,
        result: "passed".to_string(),
    };
    happened(&mut driver, START + 18_000, asked, done);
    assert!(matches!(
        refused(&mut driver, START + 19_000, of_call(call)),
        engine::Refused::AlreadyDone(c) if c == call
    ));
    let run_of_call = driver.work(asked).unwrap().work.records.halted[0].run;
    drop(driver);
    let driver = open(START + 20_000);
    let system =
        serde_json::to_value(web::system::System::of(&driver, work::Time(START + 20_000), &[]).unwrap()).unwrap();
    assert_eq!(
        system["leftBehind"],
        json!([
            {
                "work": asked.0, "item": asked.0,
                "of": { "kind": "call", "cell": "plan", "run": run_of_call.0, "call": call.0, "tool": "search" },
                "at": START + 16_000, "processes": 3
            },
            {
                "work": work.0, "item": work.0,
                "of": { "kind": "fork", "cell": "build", "run": build.0, "round": 1 },
                "at": START + 13_500, "processes": 4
            },
            {
                "work": work.0, "item": work.0, "of": { "kind": "ping", "line": "engineer", "session": 0 },
                "at": START + 13_000, "processes": 1
            },
            {
                "work": work.0, "item": work.0,
                "of": { "kind": "try", "cell": "build", "run": build.0, "round": 1, "attempt": 1 },
                "at": START + 12_000, "processes": 2
            }
        ])
    );
}

// What each work adds to the System view is kept between reads: a read works out the part of a work again only once the
// work changed, and gives what a read that works out every work's part from the records gives, over all time and over
// a span, as works are added, run, call a tool, fork and are cancelled, and as time passes with rounds under way. Fails
// where a read works out every work's part again, as each read did with every work in the store, or where the part
// kept of a work that changed is read. Milliseconds.
#[test]
fn a_read_of_the_system_works_out_again_only_the_works_that_changed_and_gives_what_their_records_give() {
    const S: u64 = 1000;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (mut driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let mut parts = web::system::Parts::default();
    // Reads at this time with the parts kept, over all time and over the span after the first minute, each as a read
    // from the records gives it: how many works' parts the first of them worked out again.
    let mut read = |driver: &driver::Driver, at: u64| -> usize {
        let now = work::Time(at);
        let spans: [Vec<u64>; 2] = [Vec::new(), vec![START + 60 * S]];
        let mut worked_out = Vec::new();
        for span in &spans {
            let kept = web::system::System::kept(driver, now, span, &mut parts).unwrap();
            worked_out.push(parts.worked_out());
            let direct = web::system::System::of(driver, now, span).unwrap();
            assert_eq!(
                serde_json::to_value(&kept).unwrap(),
                serde_json::to_value(&direct).unwrap(),
                "over {span:?} at {at}"
            );
        }
        assert_eq!(worked_out[1], 0, "a read just after another works out nothing again");
        worked_out[0]
    };
    let first = planned_in(&mut driver, "trial", START, 10 * S, 1_000);
    planned_in(&mut driver, "other", START + 60 * S, 20 * S, 2_000);
    let (asked, ..) = answered(&mut driver, START + 120 * S, 40);
    assert_eq!(
        read(&driver, START + 200 * S),
        6,
        "every work's part is worked out at the first read: the three items' and their homes'"
    );
    assert_eq!(
        read(&driver, START + 300 * S),
        0,
        "no work changed, the rounds under way only went on"
    );
    let run = driver.work(first).unwrap().work.records.rounds[0].run;
    let took = engine::Took {
        usd_micros: 7_000,
        ..engine::Took::NOTHING
    };
    happened(
        &mut driver,
        START + 400 * S,
        first,
        engine::Event::Forked {
            payer: None,
            run,
            round: 1,
            took,
            on: None,
        },
    );
    assert_eq!(read(&driver, START + 500 * S), 1, "the work that forked alone");
    let item = driver.work(asked).unwrap().item.number;
    let run = driver.work(asked).unwrap().work.records.rounds.last().unwrap().run;
    let cancel = vec![(item, driver::Asked::Cancel)];
    (driver.change(
        work::Time(START + 600 * S),
        Some("Not needed."),
        &work::Actor::Owner,
        cancel,
    ))
    .unwrap();
    assert_eq!(
        read(&driver, START + 650 * S),
        1,
        "the work cancelled alone: its round is being stopped, so the home that depends on it waits"
    );
    let returned = engine::Event::Returned {
        run,
        came: engine::Came::default(),
        spent: engine::Spent::NOTHING,
    };
    happened(&mut driver, START + 700 * S, asked, returned);
    assert_eq!(
        read(&driver, START + 750 * S),
        2,
        "the work, ended as its stopped round returned, and the home whose dependencies changed with it"
    );
    let system =
        serde_json::to_value(web::system::System::of(&driver, work::Time(START + 750 * S), &[]).unwrap()).unwrap();
    assert_eq!(system["cancelled"].as_array().map(Vec::len), Some(1), "{system}");
}

pub(super) fn one_slot_driver() -> (driver::Driver, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(&trial_flow(), &crate::routes::trial_has(&flow::Source::default())).unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(1),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    (driver, dir)
}

fn read_waits(driver: &driver::Driver, parts: &mut web::system::Parts, at: u64, weeks: &[u64]) -> Value {
    let now = work::Time(at);
    let cached = serde_json::to_value(web::system::System::kept(driver, now, weeks, parts).unwrap()).unwrap();
    let full = serde_json::to_value(web::system::System::of(driver, now, weeks).unwrap()).unwrap();
    assert_eq!(cached["waited"], full["waited"], "at {at}");
    assert_eq!(cached["weeks"], full["weeks"], "at {at}");
    cached
}

fn wait_figures(system: &Value, reason: &str) -> (u64, u64) {
    let by = system["waited"]["by"]
        .as_array()
        .unwrap()
        .iter()
        .find(|by| by["reason"] == reason)
        .unwrap_or_else(|| panic!("no figures for {reason}: {}", system["waited"]));
    (by["totalMs"].as_u64().unwrap(), by["stops"].as_u64().unwrap())
}

// A wait that begins at the time of a read is kept by the parts the read kept, and goes on in the next read as a read
// of every work gives it. The project has one slot, which the running work holds from its first round as a work begun
// holds it; the waiting work, opened later, waits for it from then. The network then fails the running work's round, a
// wait every work shares, which holds both works from that time: an outside wait comes before a slot wait. Fails where
// the kept parts give other waits than a whole read, or work a work out again.
#[test]
fn system_keeps_the_wait_started_at_the_read_time() {
    let (mut driver, _dir) = one_slot_driver();
    let running = planned(&mut driver, START + 1_000, 1_000, 1_000);
    let waiting = add_trial_work(&mut driver, "trial", START + 2_000);
    let queued = START + 3_000;
    crate::routes::open_work(&mut driver, work::Time(queued), waiting);
    let switched = START + 6_000;
    let run = round_of(&driver, running);
    happened(
        &mut driver,
        switched,
        running,
        engine::Event::Failed {
            run,
            why: "The network is down.".to_string(),
            failure: decide::run::Failure::Offline,
            resets: None,
            hindrance: None,
            spent: engine::Spent::NOTHING,
            stopped_after_ms: None,
        },
    );
    let mut parts = web::system::Parts::default();
    let weeks = [START, switched + 500];
    let first = read_waits(&driver, &mut parts, switched, &weeks[..1]);
    assert_eq!(wait_figures(&first, "slot"), (3_000, 0));
    let later = read_waits(&driver, &mut parts, switched + 1_000, &weeks);
    assert_eq!(parts.worked_out(), 0);
    assert_eq!(wait_figures(&later, "slot"), (3_000, 1));
    assert_eq!(wait_figures(&later, "offline"), (2_000, 0));
    assert_eq!(later["weeks"][0]["waited"]["totalMs"][6], 1_000);
    assert_eq!(later["weeks"][1]["waited"]["totalMs"][6], 1_000);
}

#[test]
fn system_keeps_the_first_slot_wait_from_release_through_cancellation() {
    let (mut driver, _dir) = one_slot_driver();
    planned(&mut driver, START, 1_000, 1_000);
    let waiting = add_trial_work(&mut driver, "trial", START + 2_000);
    let released = START + 3_000;
    crate::routes::open_work(&mut driver, work::Time(released), waiting);
    let mut parts = web::system::Parts::default();
    let weeks = [START];
    let first = read_waits(&driver, &mut parts, released, &weeks);
    assert_eq!(wait_figures(&first, "slot"), (0, 0));
    let later = read_waits(&driver, &mut parts, released + 1_000, &weeks);
    assert_eq!(parts.worked_out(), 0);
    assert_eq!(wait_figures(&later, "slot"), (1_000, 0));
    let item = driver.work(waiting).unwrap().item.number;
    driver
        .change(
            work::Time(released + 2_000),
            Some("Not needed."),
            &work::Actor::Owner,
            vec![(item, driver::Asked::Cancel)],
        )
        .unwrap();
    let ended = read_waits(&driver, &mut parts, released + 3_000, &weeks);
    assert_eq!(wait_figures(&ended, "slot"), (2_000, 1));
    let kept = driver.work(waiting).unwrap().work.kept_time.last().unwrap();
    assert_eq!(kept.stretches.len(), 1);
    assert_eq!(kept.stretches[0].went, work::Went::Slot);
    assert_eq!(kept.stretches[0].from, work::Time(released));
    assert_eq!(kept.stretches[0].until, work::Time(released + 2_000));
}

// An item ended as merged outside the engine is counted as a merge and as no cancel, over all time and in the week it
// ended in, dated by when it was ended and not by the latest run it finished, with what its work spent. Fails where the
// view leaves it out, as it did: nine works merged together by hand showed as an hour with no merge.
#[test]
fn an_item_merged_outside_the_engine_is_counted_as_a_merge_when_it_was_ended_with_what_its_work_spent() {
    const S: u64 = 1000;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (mut driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    // The work has finished its plan and is at its build when the item is ended; the round under way is stopped and
    // returns, and the work has ended.
    let work = planned(&mut driver, START, 10 * S, 1_000);
    let item = driver.work(work).unwrap().item.number;
    let run = driver.work(work).unwrap().work.records.rounds.last().unwrap().run;
    let ended = vec![(item, driver::Asked::MergedOutside(559))];
    (driver.change(
        work::Time(START + 100 * S),
        Some("Done in a session."),
        &work::Actor::Owner,
        ended,
    ))
    .unwrap();
    let returned = engine::Event::Returned {
        run,
        came: engine::Came::default(),
        spent: engine::Spent::NOTHING,
    };
    happened(&mut driver, START + 110 * S, work, returned);
    let at = work::Time(START + 200 * S);
    let over = |span: &[u64]| serde_json::to_value(web::system::System::of(&driver, at, span).unwrap()).unwrap();
    let all = over(&[]);
    let merged = &all["merged"][0];
    assert_eq!(all["merged"].as_array().map(Vec::len), Some(1), "{all}");
    assert_eq!(
        (
            &merged["work"],
            &merged["item"],
            &merged["at"],
            &merged["spent"]["usdMicros"]
        ),
        (&json!(work.0), &json!(item.0), &json!(START + 100 * S), &json!(1_000)),
        "{all}"
    );
    assert_eq!(all["whole"]["counts"]["merged"], 1, "{all}");
    assert_eq!(all["cancelled"], json!([]), "{all}");
    assert_eq!(
        all["added"].as_array().map(Vec::len),
        Some(2),
        "the item and its home: {all}"
    );
    assert_eq!(
        all["byWork"].as_array().map(Vec::len),
        Some(1),
        "what the work spent stays: {all}"
    );
    let weekly = over(&[START - DAY]);
    let week = &weekly["weeks"][0];
    assert_eq!(
        (&week["merged"], &week["cancelled"], &week["added"]),
        (&json!(1), &json!(0), &json!(2)),
        "{weekly}"
    );
}

/// A driver of the trial flow with the policy the System view reads costs by, as the tests of works ended outside the
/// engine open it.
fn driver_of_the_trial() -> (driver::Driver, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        new_session_at: Box::new(|_, _, _| None),
        model: Box::new(|_, _, _| Some(opus().model)),
        changed: None,
        warm: Default::default(),
    };
    let (driver, _) = driver::Driver::open(
        Box::new(crate::routes::with_account_in_use(store, "claude")),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    (driver, dir)
}

/// Ends the item of the work as merged outside the engine by this pull request at `at`, and lets the round under way
/// return, so that the work has ended.
fn ended_outside(driver: &mut driver::Driver, work: store::WorkNumber, pull: u64, at: u64) {
    let item = driver.work(work).unwrap().item.number;
    let run = driver.work(work).unwrap().work.records.rounds.last().unwrap().run;
    let ended = vec![(item, driver::Asked::MergedOutside(pull))];
    (driver.change(work::Time(at), Some("Done in a session."), &work::Actor::Owner, ended)).unwrap();
    let returned = engine::Event::Returned {
        run,
        came: engine::Came::default(),
        spent: engine::Spent::NOTHING,
    };
    happened(driver, at + 10_000, work, returned);
}

/// What a look of the watch of main read: these first-parent commits, and no commit by another than the installation's
/// identity.
fn lined(commits: Vec<driver::main_line::MainCommit>) -> driver::main_line::Read {
    driver::main_line::Read {
        commits,
        not_by: Vec::new(),
    }
}

fn main_commit(sha: &str, time: u64, pulls: Vec<u64>) -> driver::main_line::MainCommit {
    driver::main_line::MainCommit {
        sha: sha.to_string(),
        time,
        author: "Ada".to_string(),
        subject: format!("Commit {sha}"),
        pulls,
    }
}

// The merge of a work whose item was ended as merged outside the engine is read from the records, by its pull request:
// where main holds no commit that came in by it, it is listed with the work, the item, the pull request, when it was
// recorded and that its item was ended as merged outside; where a commit came in by it, it is not, but the commit is
// still outside the flow, for the engine did not merge it. The week the merge was recorded in counts it. Reference:
// acceptance 5 and 6 of the work (a work that ended `MergedOutside` is no work of the flow; a merge whose pull request
// is the pull request of no commit of main is unreachable).
#[test]
fn a_merge_recorded_outside_the_engine_is_unreachable_until_a_commit_came_in_by_its_pull_request() {
    const S: u64 = 1000;
    let (mut driver, _dir) = driver_of_the_trial();
    let work = planned(&mut driver, START, 10 * S, 1_000);
    let item = driver.work(work).unwrap().item.number;
    ended_outside(&mut driver, work, 559, START + 100 * S);
    let over = |driver: &driver::Driver, span: &[u64]| {
        serde_json::to_value(web::system::System::of(driver, work::Time(START + 200 * S), span).unwrap()).unwrap()
    };

    driver.main_line(
        work::Time(START + 150 * S),
        "trial",
        Ok(Some(lined(vec![main_commit("pushed", START + 150 * S, vec![])]))),
    );
    let system = over(&driver, &[]);
    let main = &system["outsideMain"][0];
    assert_eq!(main["cannot"], Value::Null, "{system}");
    assert_eq!(
        main["unreachable"],
        json!([{
            "work": work.0, "item": item.0, "at": START + 100 * S, "pull": 559, "by": "outside",
            "why": "Done in a session."
        }]),
        "{system}"
    );
    assert_eq!(main["commits"].as_array().map(Vec::len), Some(1), "{system}");
    let weekly = over(&driver, &[START - DAY]);
    assert_eq!(weekly["weeks"][0]["unreachable"], 1, "{weekly}");
    assert_eq!(weekly["weeks"][0]["outsideMain"], 1, "{weekly}");

    // A commit came in by the pull request: the merge is on main. The commit is outside the flow all the same.
    driver.main_line(
        work::Time(START + 160 * S),
        "trial",
        Ok(Some(lined(vec![main_commit("by-hand", START + 150 * S, vec![559])]))),
    );
    let system = over(&driver, &[]);
    let main = &system["outsideMain"][0];
    assert_eq!(main["unreachable"], json!([]), "{system}");
    assert_eq!(main["commits"][0]["sha"], "by-hand", "{system}");
    assert_eq!(main["commits"][0]["pulls"], json!([559]), "{system}");
    let weekly = over(&driver, &[START - DAY]);
    assert_eq!(weekly["weeks"][0]["unreachable"], 0, "{weekly}");
    assert_eq!(weekly["weeks"][0]["outsideMain"], 1, "{weekly}");
}

// Each project's main is read against that project's works alone: a merge another project's main holds, or fails to
// hold, is no merge of this one, and a project whose main is read before any work of it is added counts no commit and
// has no time to count from, whatever the others have. Two projects each end a work as merged outside by a pull request
// of its own; the main of one holds the other's pull request, and holds none of its own; a third project has a main and
// no work. Fails where a project's main is read against every project's works (the first project would list the
// second's merge too, and the third count its commit from the others' first work), or where a project with no work is
// left out. Reference: acceptance 5 (a project with no work has no time to count from), 6 and 8.
#[test]
fn a_projects_main_is_read_against_the_works_of_that_project_alone() {
    const S: u64 = 1000;
    let (mut driver, _dir) = driver_of_the_trial();
    let trial = planned_in(&mut driver, "trial", START, 10 * S, 1_000);
    let other = planned_in(&mut driver, "other", START + 60 * S, 10 * S, 1_000);
    ended_outside(&mut driver, trial, 559, START + 100 * S);
    ended_outside(&mut driver, other, 560, START + 120 * S);
    driver.main_line(work::Time(START + 150 * S), "trial", Ok(Some(lined(vec![]))));
    driver.main_line(
        work::Time(START + 150 * S),
        "other",
        Ok(Some(lined(vec![main_commit("held", START + 140 * S, vec![559])]))),
    );
    driver.main_line(
        work::Time(START + 150 * S),
        "bare",
        Ok(Some(lined(vec![main_commit("pushed", START + 140 * S, vec![])]))),
    );
    let system =
        serde_json::to_value(web::system::System::of(&driver, work::Time(START + 200 * S), &[]).unwrap()).unwrap();
    let projects: Vec<&str> = (system["outsideMain"].as_array().unwrap().iter())
        .map(|main| main["project"].as_str().unwrap())
        .collect();
    assert_eq!(
        projects,
        ["bare", "other", "trial"],
        "in the order of the projects' names: {system}"
    );
    let pulls = |project: usize| -> Vec<u64> {
        (system["outsideMain"][project]["unreachable"].as_array().unwrap().iter())
            .map(|merge| merge["pull"].as_u64().unwrap())
            .collect()
    };
    assert_eq!(
        pulls(1),
        [560],
        "the other project's own merge, whatever the first holds: {system}"
    );
    assert_eq!(pulls(2), [559], "the first project's own merge alone: {system}");
    let bare = &system["outsideMain"][0];
    assert_eq!(bare["commits"], json!([]), "{system}");
    assert_eq!(bare["unreachable"], json!([]), "{system}");
    assert_eq!(bare["since"], Value::Null, "{system}");
}

// How often the budget of a project's fast workflow kept the tests of a call of run_tests from their end is given by
// project and by day, the latest day first: how many such calls, and how many tests were stopped, not started and
// refused. A day runs 24 hours from the start of its week of the span, or from midnight UTC over all time.
// Reference: START is midnight UTC (1 794 268 800 000 ms is 20 767 days of 86 400 000 ms).
#[test]
fn the_calls_the_fast_budget_kept_short_of_time_are_counted_by_project_and_day() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let flow = flow::compile(
        &flow::read(&crate::routes::trial_dir().join("flow")).unwrap(),
        &crate::routes::trial_has(&flow::Source::default()),
    )
    .unwrap();
    let (mut driver, _) = driver::Driver::open(
        Box::new(store),
        vec![flow, repo_flows::home(), repo_flows::deliver()],
        crate::routes::project_slots(10),
        None,
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let short = |name: &str, how: work::ShortHow| work::Short {
        name: name.to_string(),
        how,
        millis: None,
    };
    let kept = |call, tests| engine::Event::ShortOfTime {
        call,
        budget: 600,
        tests,
    };
    let (first, call) = asking(&mut driver, START + 1_000);
    let tests = vec![
        short("slow", work::ShortHow::Stopped),
        short("later", work::ShortHow::NotStarted),
    ];
    happened(&mut driver, START + 2_000, first, kept(call, tests));
    let (second, call) = asking(&mut driver, START + DAY + 5_000);
    let tests = vec![
        short("long", work::ShortHow::Refused),
        short("with it", work::ShortHow::Refused),
    ];
    happened(&mut driver, START + DAY + 6_000, second, kept(call, tests));
    let (third, call) = asking(&mut driver, START + DAY + 7_000);
    let tests = vec![short("long", work::ShortHow::Refused)];
    happened(&mut driver, START + DAY + 8_000, third, kept(call, tests));
    let now = work::Time(START + 2 * DAY);
    let day = |day: u64, calls: usize, [stopped, not_started, refused]: [usize; 3]| {
        json!({
            "project": "trial", "day": day, "calls": calls,
            "stopped": stopped, "notStarted": not_started, "refused": refused
        })
    };
    let system = serde_json::to_value(web::system::System::of(&driver, now, &[]).unwrap()).unwrap();
    assert_eq!(
        system["shortOfTime"],
        json!([day(START + DAY, 2, [0, 0, 3]), day(START, 1, [1, 1, 0])]),
        "over all time, by the day from midnight UTC"
    );
    let week = START - 3 * 60 * 60 * 1000;
    let system = serde_json::to_value(web::system::System::of(&driver, now, &[week]).unwrap()).unwrap();
    assert_eq!(
        system["shortOfTime"],
        json!([day(week + DAY, 2, [0, 0, 3]), day(week, 1, [1, 1, 0])]),
        "over a span, by the day from the start of its week"
    );
    let system = serde_json::to_value(web::system::System::of(&driver, now, &[START + DAY]).unwrap()).unwrap();
    assert_eq!(
        system["shortOfTime"],
        json!([day(START + DAY, 2, [0, 0, 3])]),
        "only the days of the span"
    );
}

// What works spent is what each work that ended a round in the last days spent in all its life, as its budget counts it:
// the one merged work's whole spend, which is what its page says it spent. It counts while a round of it ended within the
// days, and not after: two days on it is in three days and not in one. Fails where the figure is of the days alone, or a
// work whose rounds are all before the days is counted.
#[tokio::test(start_paused = true)]
async fn what_works_spent_is_each_works_whole_spend_for_the_works_that_ended_a_round_in_the_days() {
    let running = merged().await;
    let router = &running.router;
    let work = get_json(router, "/api/v1/works/2").await;
    let spent = work["summary"]["spent"]["usdMicros"]
        .as_u64()
        .expect("what the work spent");
    assert!(spent > 0, "its rounds cost something: {work}");
    let figures = json!({
        "works": 1,
        "medianUsdMicros": spent,
        "ninthDecileUsdMicros": spent,
        "mostUsdMicros": spent,
        "unpricedWorks": 0,
    });
    assert_eq!(get_json(router, "/api/v1/system/works-spent?days=7").await, figures);
    pass(2 * DAY).await;
    assert_eq!(get_json(router, "/api/v1/system/works-spent?days=3").await, figures);
    assert_eq!(
        get_json(router, "/api/v1/system/works-spent?days=1").await,
        Value::Null,
        "no round of any work ended in the last day"
    );
}

// A work is counted by what it spent in all its life, and not by what it spent inside the days: the days begin just after the
// work's first run ended, so that the rounds of that run, which cost something, ended before them, and a later round ended
// in them. Fails where only the rounds that ended in the days are counted.
#[tokio::test(start_paused = true)]
async fn what_works_spent_counts_a_work_whose_first_rounds_ended_before_the_days_by_its_whole_spend() {
    let running = merged().await;
    let router = &running.router;
    let work = get_json(router, "/api/v1/works/2").await;
    let spent = work["summary"]["spent"]["usdMicros"]
        .as_u64()
        .expect("what the work spent");
    let mut ends: Vec<u64> = (work["steps"].as_array().unwrap().iter())
        .filter(|s| s["kind"] == "run" && s["end"]["kind"] == "finished")
        .map(|s| s["end"]["time"].as_u64().expect("when the run ended"))
        .collect();
    ends.sort_unstable();
    assert!(ends.len() >= 2, "the work ran more than one run: {ends:?}");
    // The days of one day back from a time that is just after the first run ended.
    let from = ends[0] + 1;
    assert!(
        from < ends[ends.len() - 1],
        "a later run ended after the days began: {ends:?}"
    );
    let now = get_json(router, "/api/v1/system").await["now"]
        .as_u64()
        .expect("the engine's time");
    pass(from + DAY - now).await;
    assert_eq!(
        get_json(router, "/api/v1/system/works-spent?days=1").await,
        json!({
            "works": 1,
            "medianUsdMicros": spent,
            "ninthDecileUsdMicros": spent,
            "mostUsdMicros": spent,
            "unpricedWorks": 0,
        })
    );
}

// A count of days that is no whole number from 1 to 365, or none, is refused with words and reads nothing. Fails where it
// is taken for some other count.
#[tokio::test(start_paused = true)]
async fn what_works_spent_refuses_days_that_are_none_of_one_to_365() {
    let running = merged().await;
    let router = &running.router;
    for days in ["0", "366", "x", "-1", "1.5"] {
        let (status, words) = refused(router, &format!("/api/v1/system/works-spent?days={days}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{days}: {words}");
        assert!(words.contains("days"), "{days}: {words}");
    }
    let (status, words) = refused(router, "/api/v1/system/works-spent").await;
    assert_eq!(
        (status, words.contains("days")),
        (StatusCode::BAD_REQUEST, true),
        "{words}"
    );
}

// A work whose flow never ends has no budget, and what it spent is no figure to set one by: it is left out of what works
// spent though its rounds ended in the days and cost something. The trial flow's merge is made an act that ends no work;
// the work waits for the owner at its plan's limit after rounds that each cost something. Fails where it is counted.
#[tokio::test(start_paused = true)]
async fn what_works_spent_leaves_out_a_work_whose_flow_never_ends() {
    let mut flow = trial_flow();
    let merge = flow::act_file("merge");
    let act = (flow.files.get(&merge).expect("the trial flow's merge act")).replacen(
        "ends_work = true",
        "ends_work = false",
        1,
    );
    flow.files.insert(merge, act);
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let carriers = service::Scripted::new(trial_script()).carriers(&crate::routes::projects());
    let (running, _, _) = running_kept(
        Box::new(store),
        dir,
        carriers,
        &flow,
        levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let item = json!({
        "title": "Endless",
        "dependsOn": [],
        "project": "trial",
        "flow": "trial",
        "writes": [{ "block": "request", "content": "Greet the user, please.", "value": null }],
    });
    assert_eq!(add_item(router, &item).await.0, StatusCode::OK);
    post(router, "/api/v1/engine/acts", &json!({ "kind": "open", "item": 2 })).await;
    pass(60_000).await;
    let system = get_json(router, "/api/v1/system").await;
    let rounds = (system["byWork"].as_array().unwrap().iter())
        .find(|w| w["work"] == 2)
        .map(|w| w["spent"]["rounds"].as_u64().unwrap());
    assert!(rounds.is_some_and(|rounds| rounds > 0), "its rounds ended: {system}");
    assert_eq!(get_json(router, "/api/v1/system/works-spent?days=7").await, Value::Null);
}
