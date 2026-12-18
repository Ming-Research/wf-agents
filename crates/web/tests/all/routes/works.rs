//! `GET /api/v1/works/{work}` and the content it leaves out: a version, a round, a call.

use axum::http::StatusCode;
use serde_json::{Value, json};
use store::Store;

use crate::routes::{START, get_json, greeted, pass, post, post_as, refused, running, running_scripted, trial_script};

const WHY: &str = "The cell's run had 2 returns sent back, its limit.";

#[tokio::test(start_paused = true)]
async fn fork_posts_and_continuations_page_the_same_range_and_only_posts_can_fork() {
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use decide::{RunId, Seq};
    use service::{Fork, ForkDiagnostic, ForkEnd, ForkFailed, ForkProgress, Forked, Round, RoundReply, Rounds};
    use store::Storage;
    use work::{Ran, RanOn, Time, Took, Work};

    struct Forks(AtomicUsize);

    impl Rounds for Forks {
        fn give(&self, _: Round, _: RoundReply) {
            panic!("the recorded work has ended");
        }

        fn stop(&self, _: Round, _: RoundReply) {
            panic!("the recorded work has ended");
        }

        fn fork(&self, fork: Fork) -> Pin<Box<dyn Future<Output = Result<Forked, ForkFailed>> + Send + '_>> {
            let calls = self.0.fetch_add(1, Ordering::Relaxed);
            assert!(calls < 2, "only the two accepted POSTs can ask for a fork");
            Box::pin(async move {
                fork.teller.begins(fork.run, fork.round, 1).await?;
                Ok(Forked {
                    into: fork.into,
                    answer: None,
                    text: "The answer.".to_string(),
                    diagnostic: ForkDiagnostic::started(ForkProgress {
                        end: ForkEnd::PlainText,
                        question_calls: None,
                        problem: None,
                    }),
                    took: Took {
                        usd_micros: 7,
                        ..Took::NOTHING
                    },
                    read: None,
                    first_context: None,
                    compacted_first: false,
                    held: None,
                    expired: None,
                    round: (fork.run, fork.round),
                    kept: "fork.output".to_string(),
                    account: String::new(),
                    account_addition: None,
                    instead: None,
                    usage: Vec::new(),
                    left: 0,
                })
            })
        }
    }

    let source = crate::routes::trial_flow();
    let flow = flow::compile(&source, &crate::routes::trial_has(&source)).expect("the flow compiles");
    let outline = flow::Outline::of(&flow);
    let cell = outline.cells.iter().find(|cell| cell.agent).expect("an agent cell");
    let mut work = Work::default();
    let version = "before-the-fork";
    work.added_on(version.to_string());
    work.moments.push(work::Moment {
        from: Seq(1),
        at: Time(1),
        launch: None,
    });
    let run = RunId(1);
    work.records.push_started(decide::Started {
        run,
        at: Seq(2),
        cell: cell.id.clone(),
        because: Vec::new(),
        basis: Default::default(),
    });
    let untried = RunId(2);
    let round_at = |round: u64| 8 * round;
    let first_try = |round| round_at(round) + 1;
    let retry = first_try(43) + 1;
    for round in 1..=44 {
        let at = round_at(round as u64);
        if round == 2 {
            work.records.push_started(decide::Started {
                run: untried,
                at: Seq(at - 4),
                cell: cell.id.clone(),
                because: Vec::new(),
                basis: Default::default(),
            });
            work.records.push_rounds(decide::Round {
                run: untried,
                at: Seq(at - 3),
            });
            work.given.insert((untried, 1), work::Given::Task);
            work.records.push_returned(decide::Returned {
                run: untried,
                at: Seq(at - 2),
                ended: decide::Ending::Failed,
                calls_line: None,
            });
            work.records.push_abandoned(decide::Abandoned {
                run: untried,
                at: Seq(at - 1),
                guarded: false,
            });
        }
        if round == 44 {
            work.sessions.push(work::Session {
                at: Seq(at - 1),
                line: cell.line.clone().expect("the agent's line"),
                why: work::Why::Owner,
            });
        }
        work.records.push_rounds(decide::Round { run, at: Seq(at) });
        work.given.insert((run, round), work::Given::Task);
        let ran = Ran {
            at: Seq(at + 1),
            run,
            round,
            attempt: 1,
            on: RanOn {
                program: "claude".to_string(),
                level: "1".to_string(),
                model: "model".to_string(),
                effort: None,
                directory: None,
                account: None,
            },
        };
        work.ran.push(ran.clone());
        if round == 43 {
            work.ran.push(Ran {
                at: Seq(retry),
                attempt: 2,
                ..ran
            });
        }
        work.records.push_returned(decide::Returned {
            run,
            at: Seq(at + 3),
            ended: decide::Ending::CameBack,
            calls_line: None,
        });
        work.spent.insert((run, round), work::Spent::NOTHING);
    }
    work.records.push_cancels(Seq(round_at(45)));
    let dir = tempfile::tempdir().expect("the test has a directory");
    let mut store = Store::open(dir.path().join("store.sqlite")).expect("the store opens");
    let flow_name = flow.name.clone();
    store
        .keep_flow(&store::KeptFlow {
            version: version.to_string(),
            name: flow_name.clone(),
            files: Default::default(),
            outline: outline.to_json(),
        })
        .expect("the flow is kept");
    let (_, number) = store
        .add(
            &store::First {
                title: "Review the question".to_string(),
                level: None,
                project: None,
                depends_on: Vec::new(),
                tags: Vec::new(),
                continues: None,
            },
            &flow_name,
            Time(0),
            &work,
            Default::default(),
        )
        .expect("the work is kept");
    let forks = Arc::new(Forks(AtomicUsize::new(0)));
    let mut carriers = service::Scripted::new(trial_script()).carriers(&crate::routes::projects());
    carriers.agents = forks.clone();
    let (running, _, handle) = crate::routes::running_compiled(
        Box::new(store),
        dir,
        carriers,
        flow,
        crate::routes::levels(),
        web::items_cache::BOUND_MS,
    );
    let router = &running.router;
    let path = format!("/api/v1/works/{}/runs/1/forks", number.0);
    let (status, refused) = post(router, &path, &json!({"round": 1, "question": "Why?", "into": "found"})).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        refused["error"]
            .as_str()
            .expect("the refusal")
            .contains("Upgrade the command line")
    );
    assert_eq!(forks.0.load(Ordering::Relaxed), 0);

    let (status, exact) = post(
        router,
        &path,
        &json!({"round": 23, "question": "Why?", "into": "found"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{exact}");
    assert_eq!(exact["next"], Value::Null);

    // A legacy client requires the flat round and later fields along with every other field of its fork reply.
    #[derive(Debug, PartialEq, Eq, serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct LegacyForkPage {
        into: String,
        answer: Option<String>,
        text: String,
        usd_micros: u64,
        read: Option<u64>,
        #[serde(default)]
        first_context: Option<u64>,
        #[serde(default)]
        compacted_first: bool,
        held: Option<u64>,
        expired: Option<u64>,
        round: (u64, usize),
        later: Vec<(u64, usize)>,
        kept: String,
        account: String,
        instead: Option<web::works::ForkInstead>,
        #[serde(default)]
        left: usize,
    }
    let old: LegacyForkPage = serde_json::from_value(exact).expect("the legacy client reads the full reply");
    assert_eq!(
        old,
        LegacyForkPage {
            into: "found".to_string(),
            answer: None,
            text: "The answer.".to_string(),
            usd_micros: 7,
            read: None,
            first_context: None,
            compacted_first: false,
            held: None,
            expired: None,
            round: (1, 23),
            later: (24..=43).map(|round| (1, round)).collect(),
            kept: "fork.output".to_string(),
            account: String::new(),
            instead: None,
            left: 0,
        }
    );

    let (status, first) = post(
        router,
        &path,
        &json!({"round": 1, "question": "Why?", "into": "found", "pagedLaterRounds": true}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["remaining"], 22);
    assert_eq!(first["later"], json!((2..=21).map(|n| [1, n]).collect::<Vec<_>>()));
    let next_path = |page: &Value| {
        format!(
            "/api/v1/fork-later/{}",
            page["next"].as_str().expect("the continuation")
        )
    };
    let path = next_path(&first);
    let refused_path = |run, through, offset| format!("/api/v1/fork-later/{}-{run}-1-{through}-{offset}", number.0);
    let refused_marks = [
        ("an offset between pages", refused_path(1, first_try(43), 21)),
        (
            "offset at the end of a complete page",
            refused_path(1, first_try(21), 20),
        ),
        ("a retry as the upper bound", refused_path(1, retry, 20)),
        ("a first try in another session", refused_path(1, first_try(44), 20)),
    ];
    for (reason, refused) in refused_marks {
        let (status, _, body) = crate::routes::ask(router, axum::http::Method::GET, &refused).await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "{reason}: {}",
            String::from_utf8_lossy(&body)
        );
        let error: Value = serde_json::from_slice(&body).expect("a continuation error");
        assert_eq!(error["error"], "The fork continuation does not name an available page.");
    }
    let second = get_json(router, &path).await;
    assert_eq!(get_json(router, &path).await, second);
    assert_eq!(second["remaining"], 2);
    assert_eq!(second["later"], json!((22..=41).map(|n| [1, n]).collect::<Vec<_>>()));
    let last = get_json(router, &next_path(&second)).await;
    assert_eq!(last["later"], json!([[1, 42], [1, 43]]));
    assert_eq!(last["remaining"], 0);
    assert_eq!(last["next"], Value::Null);
    let (status, _, _) = crate::routes::ask(router, axum::http::Method::GET, "/api/v1/fork-later/bad").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(forks.0.load(Ordering::Relaxed), 2);
    let recorded = handle
        .read(move |driver| {
            let kept = driver.work(number).expect("the work is kept");
            (
                kept.work.fork_began.len(),
                kept.work.forked.len(),
                kept.work.forked.iter().map(|f| f.took.usd_micros).sum::<u64>(),
            )
        })
        .await
        .expect("the engine answers");
    assert_eq!(recorded, (2, 2, 14));

    // A round with a recorded start and no first try cannot produce a fork continuation.
    let (status, refused) = post(
        router,
        &format!("/api/v1/works/{}/runs/{}/forks", number.0, untried.0),
        &json!({"round": 1, "question": "Why?", "into": "found", "pagedLaterRounds": true}),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("no round 1 of run 2 that ran")
    );
    let untried_mark = refused_path(untried.0, first_try(43), 20);
    let (status, _, body) = crate::routes::ask(router, axum::http::Method::GET, &untried_mark).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a continuation of a round that never ran: {}",
        String::from_utf8_lossy(&body)
    );
    let error: Value = serde_json::from_slice(&body).expect("a continuation error");
    assert_eq!(error["error"], "The fork continuation does not name an available page.");
}

fn spent(rounds: u64) -> Value {
    json!({
        "usdMicros": 21000 * rounds,
        "inputTokens": 3200 * rounds,
        "cacheWrittenTokens": 0,
        "unsplitTokens": 0,
        "cachedTokens": 14000 * rounds,
        "outputTokens": 450 * rounds,
        "workingMs": 1500 * rounds,
        "rounds": rounds,
    })
}

/// An agent's cell of the trial flow as a work's outline has it: given what it watches, each its last and its latest.
fn outlined(id: &str, title: &str, line: &str, watches: &[&str]) -> Value {
    let given: Vec<Value> = (watches.iter())
        .map(|block| json!({ "block": block, "kind": "lastAndLatest", "list": "watches" }))
        .collect();
    let watched: Vec<Value> = (watches.iter())
        .map(|block| json!({ "name": block, "blocks": [block], "do": null }))
        .collect();
    json!({
        "id": id, "title": title, "line": line, "agent": true, "given": given, "watches": watched, "reads": [],
        "words": null, "questions": null,
    })
}

/// The call the plan's run makes at its limit of returns.
fn at_limit() -> Value {
    json!({ "kind": "atLimit", "limit": { "of": "returns", "sentBack": 2 } })
}

// The work's rounds end at its limit of returns. The bar includes the time it has waited for the owner since then.
#[tokio::test(start_paused = true)]
async fn the_work_page_bar_shows_the_wait_after_its_last_round() {
    let running = running();
    greeted(&running.router).await;
    pass(4_500).await;

    let page = get_json(&running.router, "/api/v1/works/2").await;
    let summary = &page["summary"];
    assert_eq!(summary["state"], "owner", "{summary}");
    let bar = summary["bar"].as_str().expect("the work has a bar");
    assert!(bar.starts_with('m') && bar.ends_with('o'), "{bar}");
}

#[tokio::test(start_paused = true)]
async fn a_work_is_given_as_it_is_now_and_step_by_step_with_the_flow_it_runs_on() {
    let running = running();
    greeted(&running.router).await;
    let seen = get_json(&running.router, "/api/v1/works/2").await["summary"]["seen"].clone();
    assert!(seen.as_u64().is_some_and(|seen| seen > 0), "{seen}");
    let (opened, asked) = (START + 1000, START + 5500);
    let not_yet = |cell: &str| json!({ "cell": cell, "state": "notYet", "finished": 0, "record": null, "open": null });
    let input = |block: &str, current: Value| json!({ "block": block, "current": current, "changed": false });
    // The request is new to the plan, whose run has dealt with nothing yet.
    let for_the_request = json!([{ "kind": "changed", "block": "request", "workedFrom": null, "behind": false }]);
    let flow = get_json(&running.router, "/api/v1/flows/flow").await["flow"].clone();
    // Each of the plan's three rounds hands in a version of the plan and deals with nothing that ran it, so that the next
    // is given why it was sent back.
    let rounds: Vec<Value> = (1..=3_u64)
        .map(|number| {
            let given = match number {
                1 => json!({ "kind": "task" }),
                _ => json!({ "kind": "sentBack", "unmet": [{ "key": "dealt_with_nothing", "values": [] }] }),
            };
            json!({
                "number": number,
                "began": opened + 1500 * (number - 1),
                "ended": opened + 1500 * number,
                "given": given,
                "back": {
                    "kind": "handedIn",
                    "blocks": [{ "block": "plan", "matters": true, "value": null, "chars": 48 }],
                },
                "spent": spent(1),
                "context": null,
                "compactions": 0,
                // The engineer's first session, which the records count as none; the script records no try.
                "session": { "line": "engineer", "number": 0 },
                "tries": [],
                "missed": null,
                "estimated": false,
                // The engine's loop runs with no policy, which a line is worked out by: nothing is judged.
                "judged": { "cost": null, "time": null },
            })
        })
        .collect();
    assert_eq!(
        get_json(&running.router, "/api/v1/works/2").await,
        json!({
            "summary": {
                "number": 2,
                "item": 2,
                "flow": "trial",
                "delivers": false,
                "root": false,
                "added": START,
                "paused": null,
                "pausedBy": null,
                "now": {
                    "kind": "waits",
                    "at": "plan",
                    "on": [{
                        "kind": "halt", "halt": 2, "who": "owner", "what": at_limit(), "made": asked, "at": null,
                        "queuedFor": null, "machine": null, "held": null
                    }],
                },
                // A wait on the owner is what the work's state is, whatever it does besides.
                "state": "owner",
                "cells": [
                    { "cell": "plan", "state": "resting", "finished": 0, "record": null, "open": 1 },
                    not_yet("build"),
                    not_yet("review"),
                    not_yet("merge"),
                ],
                "spent": spent(3),
                // No ping of its sessions was sent.
                "pinged": { "usdMicros": 0, "inputTokens": 0, "cacheWrittenTokens": 0, "unsplitTokens": 0, "cachedTokens": 0, "outputTokens": 0, "workingMs": 0, "rounds": 0 },
                // No fork of a round's session was asked.
                "forked": { "usdMicros": 0, "inputTokens": 0, "cacheWrittenTokens": 0, "unsplitTokens": 0, "cachedTokens": 0, "outputTokens": 0, "workingMs": 0, "rounds": 0 },
                "last": asked,
                // Its first round began as its item was opened. The bar is read at START + 6000, 5000 ms from `from`,
                // so a cell is 52 ms. The agent ran until `asked`, 4500 ms in: cells 0 to 85 are model time; cell 86
                // has 21 ms of it, under half, and its middle is after the last round, so it and the 9 cells after it
                // are the wait for the owner.
                "from": opened,
                "bar": format!("{}{}", "m".repeat(86), "o".repeat(10)),
                // The plan's second and third rounds were given what the round before handed in, sent back.
                "sentBack": 2,
                "waits": [{ "key": "limit", "why": WHY, "ends": { "kind": "goOn", "halt": 2 } }],
                // The call holds the work, and no question of its own stands to be answered ahead.
                "ahead": 0,
                // The item was added without follow, so it is not followed and has no news and no unread message. The
                // place its news is cleared up to is the latest the work has.
                "followed": false,
                "news": [],
                "unreadMessages": [],
                "seen": seen,
                // No one has said anything in the item's talk.
                "talked": 0,
                // Its rounds run at its item's level, and the plan's line raises it no higher.
                "level": "2",
                "cellLevel": "2",
                "raise": 0,
                // The plan's line asks for nothing above its item's level, so nothing held the cell below it.
                "held": null,
                // The trial's host keeps no pull request, and its acts' carrier no repository to say what it changed.
                "pull": null,
                "changed": null,
            },
            "title": "Greet the user",
            "level": "2",
            "tags": [],
            // Its item's record: its adding, and the request written with it.
            "record": 2,
            // It depends on no item, and its home, #1, which is the only item that depends on it, has it for its main one.
            "dependencies": { "on": [], "by": [{ "item": 1, "main": true }] },
            "project": "trial",
            // The version of the flow the work runs on, as its outline has it: what its history and its card are
            // drawn from.
            "outline": {
                "kept": true,
                "cells": [
                    outlined("plan", "Plan", "engineer", &["request"]),
                    outlined("build", "Build", "engineer", &["plan", "opinions"]),
                    outlined("review", "Review", "reviewer", &["code"]),
                    {
                        "id": "merge", "title": "Merge", "line": null, "agent": false, "given": [],
                        "watches": [{ "name": "code", "blocks": ["code"], "do": null }], "reads": [], "words": null,
                        "questions": null,
                    },
                ],
                "lines": [{ "name": "engineer", "cells": ["plan", "build"] }, { "name": "reviewer", "cells": ["review"] }],
                "groups": [],
                "card": [],
            },
            "flow": flow,
            "cells": [
                {
                    "cell": "plan",
                    "needs": for_the_request,
                    // Each version by its number among its block's versions: the request's first.
                    "inputs": [json!({ "block": "request", "current": 1, "changed": true })],
                },
                {
                    "cell": "build",
                    "needs": [],
                    "inputs": [input("plan", Value::Null), input("opinions", Value::Null)],
                },
                {
                    "cell": "review",
                    "needs": [],
                    "inputs": [input("code", Value::Null)],
                },
                { "cell": "merge", "needs": [], "inputs": [input("code", Value::Null)] },
            ],
            "blocks": [
                {
                    "name": "dependencies",
                    "count": 1,
                    // Its one version holds something, and the outside wrote it, no cell.
                    "held": 1,
                    "writer": null,
                    "versions": [{
                        "at": 2,
                        "number": 1,
                        "time": START,
                        "by": { "kind": "outside" },
                        "meaning": 1,
                        "value": "merged",
                        "saidTo": null,
                        "chars": 42,
                        "empty": false,
                        // Neither is a cell's reply to the owner, and neither is news to them: the item is not followed.
                        "reply": false,
                        "read": true,
                        // Nor is any version the owner's words to a cell that was told them: no cell of this flow has words.
                        "taken": false,
                    }],
                },
                {
                    "name": "request",
                    "count": 1,
                    // Its one version holds something, and the owner wrote it, no cell.
                    "held": 1,
                    "writer": null,
                    "versions": [{
                        "at": 3,
                        "number": 1,
                        "time": START,
                        "by": { "kind": "owner" },
                        "meaning": 1,
                        "value": null,
                        "saidTo": null,
                        "chars": 23,
                        "empty": false,
                        // Neither is a cell's reply to the owner, and neither is news to them: the item is not followed.
                        "reply": false,
                        "read": true,
                        // Nor is any version the owner's words to a cell that was told them: no cell of this flow has words.
                        "taken": false,
                    }],
                },
                {
                    "name": "running",
                    "count": 2,
                    // Whether the item runs, which the outside wrote, no cell: out of the running scope as it was
                    // added, then in it as the owner opened it. The page gives the latest version, and the block's
                    // own route the rest.
                    "held": 2,
                    "writer": null,
                    "versions": [{
                        "at": 4, "number": 2, "time": opened, "by": { "kind": "outside" }, "meaning": 2,
                        "value": "running", "saidTo": null, "chars": 14, "empty": false, "reply": false, "read": true,
                        "taken": false,
                    }],
                },
            ],
            "steps": [
                // What the add wrote for the owner is a step, kept as the owner's; what it wrote of the outside's
                // blocks, whether it runs at place 1 and the dependencies at place 2, is a version of each and no step,
                // and so is whether it runs as its item was opened, at place 4. The slot the driver gave it then, at
                // place 5, is no step either.
                {
                    "kind": "wrote",
                    "at": 3,
                    "time": START,
                    "block": "request",
                    "by": { "kind": "owner" },
                    "changed": true,
                    "value": null,
                    "chars": 23,
                    "actor": "Owner",
                    "why": null,
                },
                {
                    "kind": "run",
                    "run": 1,
                    "cell": "plan",
                    "at": 6,
                    "time": opened,
                    "because": for_the_request,
                    "basis": [
                        { "block": "plan", "version": null },
                        { "block": "request", "version": 1 },
                    ],
                    "rounds": rounds,
                    // A halt at a limit is no call of a tool, whose time and the size of its result are judged.
                    "halts": [{ "halt": 2, "what": at_limit(), "made": asked, "done": null, "chars": null, "time": null, "size": null }],
                    // The run is open, at the owner's call.
                    "end": null,
                    "spent": spent(3),
                },
            ],
            // The whole history is given: nothing comes before it.
            "earlier": null,
            // No question of the work's own is asked.
            "questions": [],
            // No cell of the trial flow takes the owner's messages.
            "speaking": [
                {
                    "to": { "kind": "line", "line": "engineer" },
                    "cell": null,
                    "refused": "no cell of the line `engineer` takes the owner's messages",
                },
                {
                    "to": { "kind": "line", "line": "reviewer" },
                    "cell": null,
                    "refused": "no cell of the line `reviewer` takes the owner's messages",
                },
            ],
        })
    );
}

// A part of a work's history is read by its own route: the latest, or the steps before a place, with what comes
// before them, and the same steps as the work's page gives where the work is short, with the versions they name as the
// page gives them; a request it cannot read, or of a work there is none of, is refused. Fails where the route gives
// other steps or versions than the page, or a step after the place.
#[tokio::test(start_paused = true)]
async fn a_part_of_a_works_history_is_read_by_its_own_route() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let page = get_json(router, "/api/v1/works/2").await;
    let latest = get_json(router, "/api/v1/works/2/steps").await;
    assert_eq!(latest["steps"], page["steps"]);
    assert_eq!(latest["earlier"], Value::Null);
    // The part holds the versions its steps name, each as the page gives it, its blocks counted as the page counts them.
    let blocks = latest["blocks"].as_array().expect("the part's blocks");
    assert!(!blocks.is_empty(), "the run started from a request");
    for block in blocks {
        let whole = (page["blocks"].as_array().unwrap().iter())
            .find(|whole| whole["name"] == block["name"])
            .expect("the page gives the block");
        for key in ["count", "held", "writer"] {
            assert_eq!(block[key], whole[key], "{key} of {}", block["name"]);
        }
        for version in block["versions"].as_array().unwrap() {
            assert!(whole["versions"].as_array().unwrap().contains(version), "{version}");
        }
    }
    let places = |part: &Value| -> Vec<u64> {
        (part["steps"].as_array().unwrap().iter())
            .map(|step| step["at"].as_u64().unwrap())
            .collect()
    };
    let before = get_json(router, "/api/v1/works/2/steps?before=4").await;
    // Before the place 4 stands the request written as the item was added, at 3; what the engine wrote then, whether
    // the work runs at 1 and what it waits for at 2, is no step.
    assert_eq!(places(&before), [3]);
    assert_eq!(before["earlier"], Value::Null);
    assert_eq!(
        refused(router, "/api/v1/works/2/steps?after=4").await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(refused(router, "/api/v1/works/9/steps").await.0, StatusCode::NOT_FOUND);
}

// One run is read whole by its own route, whatever its age: the run as the work's page gives it, with the sessions it
// began and the versions it wrote. The greeted plan's first round is stopped by the run guard, and the round is tried
// again in a new session of its line, which the run began; its next three rounds deal with nothing that ran them, and
// at its limit of returns it has written nothing. Let go on, it hands in the plan and finishes, and its version of the
// plan is among what it wrote. A run the work has not, or a work there is none of, is refused. Fails where the route
// gives the run otherwise than the page does, or leaves out a session it began or what it wrote.
#[tokio::test(start_paused = true)]
async fn a_run_is_read_whole_by_its_own_route() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut script = trial_script();
    let rounds = &mut script.flows.get_mut("trial").unwrap().rounds;
    let first = rounds.iter_mut().find(|r| r.cell == "plan" && r.round == 1).unwrap();
    first.fails = Some("The run guard stopped the round.".to_string());
    first.failure = Some(decide::run::Failure::Guarded);
    // The round after the stopped one deals with nothing, as the three before the limit do.
    let mut fourth = rounds
        .iter()
        .find(|r| r.cell == "plan" && r.round == 3)
        .unwrap()
        .clone();
    fourth.round = 4;
    rounds.push(fourth);
    let running = running_scripted(Box::new(store), dir, script);
    let router = &running.router;
    greeted(router).await;
    // The stopped round, and the three that deal with nothing, a second and a half each.
    pass(3000).await;
    let run_of = |page: &Value| {
        let mut run = (page["steps"].as_array().unwrap().iter())
            .find(|step| step["kind"] == json!("run") && step["run"] == json!(1))
            .unwrap()
            .clone();
        run.as_object_mut().unwrap().remove("kind");
        run
    };
    let page = get_json(router, "/api/v1/works/2").await;
    let sessions: Vec<Value> = (page["steps"].as_array().unwrap().iter())
        .filter(|step| step["kind"] == json!("session"))
        .cloned()
        .collect();
    assert_eq!(sessions.len(), 1, "{page}");
    assert_eq!(sessions[0]["line"], json!("engineer"));
    assert_eq!(sessions[0]["why"], json!({ "kind": "guarded" }));
    let read = get_json(router, "/api/v1/works/2/runs/1").await;
    assert_eq!(
        read,
        json!({ "run": run_of(&page), "sessions": sessions, "blocks": [] })
    );
    // A session lets the plan go on past its limit, and its next round hands in the plan.
    let halt = page["summary"]["now"]["on"][0]["halt"].clone();
    assert_eq!(
        post_as(
            router,
            "/api/v1/works/2/acts",
            &json!({ "kind": "goOn", "halt": halt }),
            Some("session:reviewer"),
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    pass(2000).await;
    let page = get_json(router, "/api/v1/works/2").await;
    let read = get_json(router, "/api/v1/works/2/runs/1").await;
    assert_eq!(read["run"], run_of(&page));
    let released = read["run"]["halts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["halt"] == halt)
        .unwrap();
    assert!(released["done"].is_u64(), "{released}");
    assert_eq!(released["actor"], json!({ "Session": "reviewer" }));
    assert_eq!(read["run"]["end"]["kind"], json!("finished"), "{read}");
    let written: Vec<(&Value, Vec<&Value>)> = (read["blocks"].as_array().unwrap().iter())
        .map(|block| {
            let numbers = block["versions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| &v["number"])
                .collect();
            (&block["name"], numbers)
        })
        .collect();
    assert_eq!(written, [(&json!("plan"), vec![&json!(1)])]);
    assert_eq!(refused(router, "/api/v1/works/2/runs/9").await.0, StatusCode::NOT_FOUND);
    assert_eq!(refused(router, "/api/v1/works/9/runs/1").await.0, StatusCode::NOT_FOUND);
}

// A block's versions are read a page at a time by a route of their own: the versions that hold something, as the work's
// page gives them where the block is short, none before the first, and a page of one; a request that cannot be read, a
// page larger than a page holds, a block the work does not have, or a work there is none of, is refused. Fails where the
// route gives other versions than the page, takes a page past its bound, or reads a block the work does not have as
// empty.
#[tokio::test(start_paused = true)]
async fn a_blocks_versions_are_read_a_page_at_a_time_by_their_own_route() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let page = get_json(router, "/api/v1/works/2").await;
    let request = (page["blocks"].as_array().unwrap().iter())
        .find(|block| block["name"] == json!("request"))
        .expect("the request is a block of the page");
    assert_eq!(
        get_json(router, "/api/v1/works/2/blocks/request/versions").await,
        json!({ "versions": request["versions"], "earlier": 0 })
    );
    assert_eq!(
        get_json(router, "/api/v1/works/2/blocks/request/versions?before=2&count=1").await,
        json!({ "versions": request["versions"], "earlier": 0 })
    );
    assert_eq!(
        get_json(router, "/api/v1/works/2/blocks/request/versions?before=1").await,
        json!({ "versions": [], "earlier": 0 })
    );
    for (path, status) in [
        (
            "/api/v1/works/2/blocks/request/versions?count=11",
            StatusCode::BAD_REQUEST,
        ),
        (
            "/api/v1/works/2/blocks/request/versions?after=1",
            StatusCode::BAD_REQUEST,
        ),
        ("/api/v1/works/2/blocks/nothing/versions", StatusCode::NOT_FOUND),
        ("/api/v1/works/9/blocks/request/versions", StatusCode::NOT_FOUND),
    ] {
        assert_eq!(refused(router, path).await.0, status, "{path}");
    }
    assert_eq!(
        refused(router, "/api/v1/works/2/blocks/nothing/versions").await.1,
        "W2 has no block nothing."
    );
}

#[tokio::test(start_paused = true)]
async fn a_version_a_round_and_a_call_are_given_with_their_content() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    assert_eq!(
        get_json(router, "/api/v1/works/2/versions/request/1").await,
        json!({ "block": "request", "number": 1, "content": "Greet the user, please." })
    );
    assert_eq!(
        get_json(router, "/api/v1/works/2/runs/1/rounds/1").await,
        json!({
            "run": 1,
            "number": 1,
            "results": [],
            "handed": [{ "block": "plan", "content": "The plan as plan wrote it in its run 1, round 1." }],
        })
    );
    assert_eq!(
        get_json(router, "/api/v1/works/2/halts/2").await,
        json!({ "halt": 2, "what": at_limit(), "result": null })
    );

    let answer = json!({ "kind": "goOn", "halt": 2 });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &answer).await.0,
        StatusCode::NO_CONTENT
    );
    let answered = json!({ "halt": 2, "what": at_limit(), "result": service::GO_ON });
    assert_eq!(get_json(router, "/api/v1/works/2/halts/2").await, answered);
    // The plan's run goes on, its fourth round given why the third was sent back, and hands in the plan a second and a
    // half later.
    pass(1600).await;
    assert_eq!(
        get_json(router, "/api/v1/works/2/runs/1/rounds/4").await,
        json!({
            "run": 1,
            "number": 4,
            "results": [],
            "handed": [{ "block": "plan", "content": "The plan as plan wrote it in its run 1, round 4." }],
        })
    );
}

#[tokio::test(start_paused = true)]
async fn what_there_is_none_of_is_refused_with_why() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let none = StatusCode::NOT_FOUND;
    assert_eq!(
        refused(router, "/api/v1/works/9").await,
        (none, "There is no work W9.".to_string())
    );
    assert_eq!(
        refused(router, "/api/v1/works/9/halts/2").await,
        (none, "There is no work W9.".to_string())
    );
    assert_eq!(
        refused(router, "/api/v1/works/2/versions/request/2").await,
        (none, "W2 has no version 2 of request.".to_string())
    );
    assert_eq!(
        refused(router, "/api/v1/works/2/runs/1/rounds/7").await,
        (none, "W2 has no round 7 of run 1.".to_string())
    );
    assert_eq!(
        refused(router, "/api/v1/works/2/halts/3").await,
        (none, "W2 has no halt 3.".to_string())
    );
    let (status, words) = refused(router, "/api/v1/works/one").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(words.starts_with("The path cannot be read: "), "{words}");
}

// A version says whether it holds nothing as the engine recorded it, and the route works out nothing of its own: words
// of only whitespace hold nothing though their length is not nought, and the owner's request holds what it says. Well
// under a second alone, the engine's loop in memory; no other test holds the route to what the engine recorded.
#[tokio::test(start_paused = true)]
async fn a_version_says_whether_it_holds_nothing_as_the_engine_recorded_it() {
    let running = running();
    let router = &running.router;
    greeted(router).await;
    let blank = json!({ "kind": "write", "block": "opinions", "content": " \n  ", "value": null });
    assert_eq!(
        post(router, "/api/v1/works/2/acts", &blank).await,
        (StatusCode::NO_CONTENT, Value::Null)
    );
    let page = get_json(router, "/api/v1/works/2").await;
    let first = |name: &str| {
        let blocks = page["blocks"].as_array().unwrap();
        let block = blocks.iter().find(|b| b["name"] == name).unwrap();
        let version = &block["versions"][0];
        (version["chars"].clone(), version["empty"].clone())
    };
    assert_eq!(first("opinions"), (json!(4), json!(true)));
    assert_eq!(first("request"), (json!(23), json!(false)));
}
