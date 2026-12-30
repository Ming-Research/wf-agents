//! The views of the tool `look`, as the engine's loop asks for them ([`web::look::Looking`]): each worked out from a
//! driver over a store of items added here, in the words of the repository's file of the tool, read as the engine reads
//! the files beside the flows. The trial flow is given a card of its request, as the repository's flows have cards.

use std::path::Path;

use serde_json::Value;
use service::{HostBranch, HostRead, OpenPull, Views};
use store::{ItemNumber, Store, WorkNumber};
use web::look::Looking;

use crate::routes::{START, levels, project_slots, projects, times, trial_dir, trial_has};

const S: u64 = 1000;

/// The file of the tool as the engine reads it beside the repository's flows.
pub(super) fn tool() -> flow::agents::Tool {
    let mut beside = repo_flows::beside();
    beside.tools.remove("look").expect("the tool `look` has a file")
}

/// The views in the words of the tool's file, its bounds changed by `bound`.
pub(super) fn looking(bound: impl FnOnce(&mut flow::agents::ViewBounds)) -> Looking {
    let mut tool = tool();
    bound(tool.bounds.as_mut().expect("the file gives bounds"));
    looking_with(tool)
}

pub(super) fn looking_with(tool: flow::agents::Tool) -> Looking {
    let standing = service::Standing::cell(levels(), projects(), times());
    Looking::live(tool, standing, service::Swap::new(account_programs())).expect("the views are made")
}

/// The model the rounds of the tests ran on.
pub(super) fn opus() -> work::RanOn {
    work::RanOn {
        program: "claude".to_string(),
        level: "2".to_string(),
        model: "opus".to_string(),
        effort: None,
        directory: None,
        account: None,
    }
}

/// A new directory, in memory where the system keeps files there: a store in it waits on no disk, as the driver's own
/// tests keep theirs. A test that writes the store hundreds of times takes this in place of `tempfile::tempdir`.
pub(super) fn in_memory_dir() -> tempfile::TempDir {
    let in_memory = Path::new("/dev/shm");
    let dir = if in_memory.is_dir() {
        tempfile::tempdir_in(in_memory)
    } else {
        tempfile::tempdir()
    };
    dir.expect("a directory for the store")
}

/// The agents' programs the views say of an account's usage by: claude's, which says usage, and codex's, which says it
/// of an account of a login and not of one of an API key.
pub(super) fn account_programs() -> Vec<service::AccountProgram> {
    let program = |name: &str, usage_by_token, usage_by_login| service::AccountProgram {
        name: name.to_string(),
        adding: String::new(),
        life_ms: None,
        login_command: None,
        usage_by_token,
        usage_by_login,
        pricing: service::Pricing {
            written_short: 1.25,
            written_long: 2.0,
            output: Some(5.0),
            read_most: 0.1,
            reports_cost: true,
        },
    };
    vec![program("claude", true, true), program("codex", false, true)]
}

/// A driver over a new store, with the trial flow, its card showing the request, and the flow of what only delivers.
/// The account `in-use` of claude is added and taken.
pub(super) fn opened() -> (tempfile::TempDir, driver::Driver) {
    opened_with(|store| crate::routes::with_account_in_use(store, "claude"))
}

/// [`opened`], over a store that `with` has changed: one with no account, where `with` changes nothing.
pub(super) fn opened_with(with: impl FnOnce(Store) -> Store) -> (tempfile::TempDir, driver::Driver) {
    let dir = tempfile::tempdir().unwrap();
    let store = with(Store::open(dir.path().join("store.sqlite")).unwrap());
    (dir, driver_over(store))
}

pub(super) fn driver_over(store: Store) -> driver::Driver {
    driver_over_with(store, [])
}

fn driver_over_with(store: Store, extra: impl IntoIterator<Item = flow::Compiled>) -> driver::Driver {
    let mut source = flow::read(&trial_dir().join("flow")).unwrap();
    source.flow = source.flow.replacen("order = [", "card = [\"request\"]\norder = [", 1);
    let flow = flow::compile(&source, &trial_has(&flow::Source::default())).unwrap();
    let policy = driver::Policy {
        samples: 2,
        program: Some("claude".to_string()),
        model_of: Box::new(|_, model| model.to_string()),
        model: Box::new(|_, _, _| Some(opus().model)),
        new_session_at: Box::new(|_, _, _| None),
        changed: None,
        warm: Default::default(),
    };
    let (driver, _) = driver::Driver::open(
        Box::new(store),
        [flow, repo_flows::home(), repo_flows::deliver()]
            .into_iter()
            .chain(extra)
            .collect(),
        project_slots(10),
        Some(policy),
        work::Time(START),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    driver
}

/// A root of the project's tree, as the owner adds one, that only delivers.
pub(super) fn home(driver: &mut driver::Driver, project: &str) -> ItemNumber {
    let new = driver::NewItem {
        title: format!("Deliver {project}"),
        level: Some("2".to_string()),
        default_level: "2".to_string(),
        project: project.to_string(),
        flow: "home".to_string(),
        root: true,
        ..driver::NewItem::default()
    };
    driver.add(work::Time(START), new, &work::Actor::Owner).unwrap().0
}

/// An item of the trial flow with this request, added by the owner under these items and depending on those.
pub(super) fn add(
    driver: &mut driver::Driver,
    (title, project, request): (&str, &str, &str),
    under: &[ItemNumber],
    depends_on: &[ItemNumber],
) -> (ItemNumber, WorkNumber) {
    let new = driver::NewItem {
        title: title.to_string(),
        level: Some("2".to_string()),
        default_level: "2".to_string(),
        project: project.to_string(),
        depends_on: depends_on.to_vec(),
        flow: "trial".to_string(),
        writes: vec![driver::FirstWrite {
            block: decide::BlockId("request".to_string()),
            content: request.to_string(),
            value: None,
        }],
        under: under.to_vec(),
        ..driver::NewItem::default()
    };
    let (item, work, _, _) = driver.add(work::Time(START), new, &work::Actor::Owner).unwrap();
    (item, work)
}

/// The driver takes what happened to the work at this time.
pub(super) fn happened(driver: &mut driver::Driver, at: u64, work: WorkNumber, event: engine::Event) {
    driver.happened(work::Time(at), work, event).unwrap();
}

/// The work's item is opened in the running scope, and its plan's round hands in the plan.
pub(super) fn planned(driver: &mut driver::Driver, at: u64, work: WorkNumber) {
    crate::routes::open_work(driver, work::Time(at), work);
    let run = (driver.pending().into_iter())
        .find_map(|todo| match todo.effect {
            engine::Effect::Round { run, .. } if todo.work == work => Some(run),
            _ => None,
        })
        .expect("a round of the plan is given");
    happened(
        driver,
        at,
        work,
        engine::Event::Ran {
            run,
            attempt: 1,
            on: opus(),
        },
    );
    let plan = engine::Handed {
        block: decide::BlockId("plan".to_string()),
        content: "The plan.".to_string(),
        matters: true,
        value: None,
    };
    let returned = engine::Event::Returned {
        run,
        came: engine::Came::hands_in(vec![plan]),
        spent: engine::Spent::NOTHING,
    };
    happened(driver, at + 10 * S, work, returned);
}

/// What the views give at this time, asked by a work of an item of this project.
pub(super) fn look(driver: &driver::Driver, looking: &Looking, at: u64, project: &str, input: &str) -> String {
    looking.look(driver, work::Time(at), (WorkNumber(1), Some(project)), input, None)
}

/// What the views give at this time, asked by a work of an item of this project, with what its host said.
fn look_hosted(driver: &driver::Driver, looking: &Looking, at: u64, host: &HostRead, input: &str) -> String {
    let asking = (WorkNumber(1), Some(host.project.as_str()));
    looking.look(driver, work::Time(at), asking, input, Some(host))
}

/// What a result gives under the heading of its first view.
pub(super) fn first_view(result: &str) -> &str {
    let (_, after) = result.split_once("\n## ").expect("a view is given");
    let (_, view) = after.split_once('\n').expect("the view has a heading");
    view
}

/// The view a note that says what is cut asks for the rest by, as a request of one view.
pub(super) fn asked_in(text: &str) -> Option<String> {
    let (_, after) = text.rsplit_once("ask `")?;
    let (ask, _) = after.split_once('`')?;
    Some(format!("[{ask}]"))
}

/// The view of the request, as the result names it.
fn named(view: &str) -> String {
    serde_json::from_str::<Value>(view).unwrap().to_string()
}

#[tokio::test(start_paused = true)]
async fn each_recipient_view_matches_the_architects_conversation_and_the_stored_latest_number() {
    use service::{Message, ScopeAct, Scripted, Service, TokioClock};
    use work::talk::Who;

    let mut source = crate::routes::trial_flow();
    // A long role can fit on its own while exceeding the space left by another view.
    let engineer = "engineer".repeat(300);
    for cell in source.cells.values_mut() {
        *cell = cell.replace("line = \"engineer\"", &format!("line = \"{engineer}\""));
    }
    let line = source.files.remove("lines/engineer.toml").unwrap();
    source.files.insert(format!("lines/{engineer}.toml"), line);
    let plan = source.cells.get_mut("plan").unwrap();
    *plan = plan
        .replace(
            "watches = [\"request\"]",
            &format!("watches = [\"request\", \"{engineer}_agent_messages\"]\nreads = [\"{engineer}_fyi_messages\"]"),
        )
        .replace(
            "[kinds]",
            &format!(
                "[kinds]\n{engineer}_agent_messages = {{ new_entries = 3 }}\n{engineer}_fyi_messages = {{ latest_entries = 3 }}"
            ),
        );
    source.files.extend(test_support::texts(&[
        (
            "../data/of_a_line/agent_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/agent_messages.toml"),
        ),
        (
            "../data/of_a_line/fyi_messages.toml",
            include_str!("../../../../../flow/data/of_a_line/fyi_messages.toml"),
        ),
    ]));
    let trial = flow::compile(&source, &crate::routes::trial_has_with_messages(&source)).unwrap();
    let store = crate::routes::with_account_in_use(Store::in_memory().unwrap(), "claude");
    let mut carriers = Scripted::new(crate::routes::trial_script()).carriers(&projects());
    carriers.conversation_tool = Some(repo_flows::beside().tools.remove("conversation").unwrap());
    let (mut service, _inbox) = Service::open(
        Box::new(store),
        vec![trial, keeper_flow(3)],
        carriers,
        std::sync::Arc::new(TokioClock::new(work::Time(START))),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let add = |service: &mut Service, title: &str, project: &str, under: Option<ItemNumber>| {
        let root = under.is_none();
        let (reply, mut result) = tokio::sync::oneshot::channel();
        service
            .take(Message::Add {
                item: driver::NewItem {
                    title: title.into(),
                    project: project.into(),
                    default_level: "2".into(),
                    root,
                    follow: !root,
                    under: under.into_iter().collect(),
                    flow: if root { "keeper" } else { "trial" }.into(),
                    writes: if root {
                        vec![]
                    } else {
                        vec![driver::FirstWrite {
                            block: "request".into(),
                            content: "Check it.\n".repeat(300),
                            value: None,
                        }]
                    },
                    ..driver::NewItem::default()
                },
                by: work::Actor::Owner,
                reply,
            })
            .unwrap();
        let (item, work, _) = result.try_recv().unwrap().unwrap();
        (item, work)
    };
    let open = |service: &mut Service, item| {
        let (reply, mut result) = tokio::sync::oneshot::channel();
        service
            .take(Message::Scope {
                act: ScopeAct::Open(item),
                by: work::Actor::Owner,
                reply,
            })
            .unwrap();
        result.try_recv().unwrap().unwrap();
    };
    let event = |service: &mut Service, work, event| service.take(Message::Happened { work, event }).unwrap();
    let (root, architect) = add(&mut service, "Keeper", "trial", None);
    let (active, working) = add(&mut service, "Active", "trial", Some(root));
    let (foreign, foreign_work) = add(&mut service, "Other", "other", None);
    open(&mut service, active);
    for (work, text) in [
        (working, "Visible own message."),
        (foreign_work, "Hidden foreign message."),
    ] {
        event(
            &mut service,
            work,
            engine::Event::Talked {
                who: Who::Architect,
                to: Who::Owner,
                after: 0,
                text: text.into(),
            },
        );
    }
    let (reply, mut marked) = tokio::sync::oneshot::channel();
    service
        .take(Message::Act {
            work: working,
            act: service::Act::Mark {
                of: decide::Heard::Talk { n: 1 },
                read: true,
            },
            by: work::Actor::Owner,
            reply,
        })
        .unwrap();
    marked.try_recv().unwrap().unwrap();
    let marks = |service: &Service| {
        service
            .driver()
            .work(working)
            .unwrap()
            .work
            .records
            .read_marks
            .iter()
            .cloned()
            .collect::<Vec<_>>()
    };
    let before = marks(&service);
    assert_eq!(before.len(), 1);
    open(&mut service, root);
    let item_bound = 2300;
    let query = serde_json::json!([{"item":active.0,"part":"recipients"}]).to_string();
    let limited = looking(|bounds| bounds.item = item_bound);
    let result = look(service.driver(), &limited, START, "trial", &query);
    let body = first_view(&result);
    assert!(body.len() <= item_bound, "{result}");
    let (notice, fallback) = body
        .split_once(" Use `conversation` with `")
        .expect("the limit notice gives a conversation request");
    assert_eq!(
        notice,
        "Recipients incomplete: the list exceeds the 2300-byte limit even when asked for by itself."
    );
    let fallback = fallback.strip_suffix("` for the full list.").unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(fallback).unwrap(),
        serde_json::json!({"item":active.0,"before":0})
    );
    assert_eq!(asked_in(body), None, "{result}");
    let run = service
        .driver()
        .pending()
        .into_iter()
        .find_map(|todo| match todo.effect {
            engine::Effect::Round { run, .. } if todo.work == architect => Some(run),
            _ => None,
        })
        .unwrap();
    // Feed both calls to the handler before another agent round can change the items.
    let requests = [
        fallback.to_string(),
        serde_json::json!({"item":root.0,"before":0}).to_string(),
    ]
    .map(|input| work::Ask::Tool {
        name: "conversation".into(),
        input,
    });
    event(
        &mut service,
        architect,
        engine::Event::Ran {
            run,
            attempt: 1,
            on: opus(),
        },
    );
    event(
        &mut service,
        architect,
        engine::Event::Returned {
            run,
            came: engine::Came::asks(requests.into()),
            spent: engine::Spent::NOTHING,
        },
    );
    let kept = service.driver().work(architect).unwrap();
    let replies = kept
        .work
        .records
        .halted
        .iter()
        .map(|halted| kept.work.results[&halted.halt].read().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(replies.len(), 2, "{replies:?}");
    let comparisons = [(active, working), (root, architect)]
        .into_iter()
        .zip(replies)
        .map(|((item, work), reply)| {
            let prefix = format!("Conversation of {item}. Available recipients: ");
            let roles = reply
                .lines()
                .next()
                .unwrap()
                .strip_prefix(&prefix)
                .expect("the reply is for this item");
            (
                roles.to_string(),
                work::talk::latest(service.driver().work(work).unwrap().work),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(marks(&service), before);
    assert_eq!(comparisons, [(format!("owner, {engineer}."), 1), ("owner.".into(), 0)]);
    let views = [active.0, root.0, foreign.0, 999].map(|item| serde_json::json!({"item":item,"part":"recipients"}));
    let result = look(
        service.driver(),
        &looking(|_| {}),
        START,
        "trial",
        &serde_json::to_string(&views).unwrap(),
    );
    let bodies: Vec<_> = result
        .split("\n## ")
        .skip(1)
        .map(|view| view.split_once('\n').unwrap().1.trim_end())
        .collect();
    assert_eq!(
        bodies,
        [
            format!(
                "Available recipients: {} Latest message: {}.",
                comparisons[0].0, comparisons[0].1
            ),
            format!(
                "Available recipients: {} No messages (latest: {}).",
                comparisons[1].0, comparisons[1].1
            ),
            "Talk unavailable to this caller.".into(),
            "Talk unavailable to this caller.".into(),
        ]
    );
    assert_eq!(marks(&service), before);
    let directory = look(
        service.driver(),
        &looking(|_| {}),
        START,
        "trial",
        r#"[{"messages":0,"sender":"architect","recipient":"owner"}]"#,
    );
    assert!(directory.contains(&format!("{active} message 1")), "{directory}");
    assert!(!directory.contains(&format!("{foreign} message 1")), "{directory}");
    assert_eq!(marks(&service), before);
    let cut = looking(|bounds| {
        bounds.total = 3300;
        bounds.text = 1000;
    });
    let mixed = serde_json::json!([{"text":active.0,"block":"request"}, views[0]]);
    let result = look(service.driver(), &cut, START, "trial", &mixed.to_string());
    let (_, recipients) = result.rsplit_once("\n## ").expect("the recipient view ran");
    let (_, body) = recipients.split_once('\n').unwrap();
    assert_eq!(
        body,
        format!("Recipients incomplete: ask `{}` by itself.", views[0]),
        "{result}"
    );
    let retry = asked_in(body).expect("a copyable request for the complete role list");
    let complete = look(service.driver(), &cut, START, "trial", &retry);
    assert_eq!(first_view(&complete), bodies[0]);
    assert_eq!(marks(&service), before);

    assert!(bodies[0].len() > item_bound);
    let limited = looking(|bounds| bounds.total = 2500);
    let result = look(service.driver(), &limited, START, "trial", &retry);
    let body = first_view(&result);
    assert!(
        body.ends_with(&format!(" Use `conversation` with `{fallback}` for the full list.")),
        "{result}"
    );
    assert_eq!(asked_in(body), None, "{result}");
}

#[test]
fn an_architect_looks_up_recipients_and_lists_recorded_roles() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let (item, work) = add(&mut driver, ("Own item", "trial", "Check it."), &[root], &[]);
    let (foreign, _) = add(&mut driver, ("Foreign item", "other", "Check it."), &[other], &[]);
    happened(
        &mut driver,
        START + S,
        work,
        engine::Event::Talked {
            who: work::talk::Who::Owner,
            to: work::talk::Who::Architect,
            after: 0,
            text: "Omit the body from the directory.".to_string(),
        },
    );
    let before = driver.work(work).unwrap().work.records.read_marks.len();
    let views = serde_json::json!([
        {"item": item.0, "part": "recipients"},
        {"item": root.0, "part": "recipients"},
        {"item": foreign.0, "part": "recipients"},
        {"messages": 0, "sender": "owner", "recipient": "architect"}
    ]);
    let result = look(&driver, &looking(|_| {}), START + 2 * S, "trial", &views.to_string());
    assert!(result.contains("Available recipients: owner"), "{result}");
    assert!(result.contains("Latest message: 1"), "{result}");
    assert!(result.contains("No messages"), "{result}");
    assert!(result.contains("unavailable"), "{result}");
    assert!(result.contains(&format!("#{} message 1", item.0)), "{result}");
    assert!(result.contains("owner to architect"), "{result}");
    assert!(result.contains("Message directory complete"), "{result}");
    assert!(!result.contains("Omit the body"), "{result}");
    assert_eq!(driver.work(work).unwrap().work.records.read_marks.len(), before);

    for _ in 0..5 {
        happened(
            &mut driver,
            START + 3 * S,
            work,
            engine::Event::Talked {
                who: work::talk::Who::Owner,
                to: work::talk::Who::Architect,
                after: 0,
                text: "Omit this body too.".into(),
            },
        );
    }
    happened(
        &mut driver,
        START + 4 * S,
        work,
        engine::Event::Talked {
            who: work::talk::Who::Owner,
            to: work::talk::Who::Architect,
            after: 0,
            text: "Outside the directory interval.".into(),
        },
    );
    let bound = 290;
    let looking = looking(|bounds| bounds.messages = Some(bound));
    let since = START + S;
    let end = START + 4 * S;
    let mut request = serde_json::json!([{"messages": 0, "sender": "owner", "recipient": "architect", "since": since, "before": end}]).to_string();
    let mut numbers = Vec::new();
    let mut pages = 0;
    let mut complete = false;
    for _ in 0..6 {
        let result = look(&driver, &looking, START + 3 * S, "trial", &request);
        let view = first_view(&result);
        assert!(view.len() <= bound && !view.contains("Omit"), "{result}");
        pages += 1;
        for line in view.lines().filter(|line| line.starts_with('#')) {
            let (address, _) = line.split_once(" at ").unwrap();
            let (given_item, number) = address.split_once(" message ").unwrap();
            assert_eq!(given_item, item.to_string());
            numbers.push(number.parse::<u64>().unwrap());
        }
        let Some(next) = asked_in(view) else {
            complete = view.contains("Message directory complete");
            break;
        };
        let cursor: Value = serde_json::from_str(&next).unwrap();
        assert_eq!(cursor[0]["sender"], "owner");
        assert_eq!(cursor[0]["recipient"], "architect");
        assert_eq!(cursor[0]["since"], since);
        assert_eq!(cursor[0]["before"], end);
        request = next;
    }
    assert!(pages > 1 && complete, "{numbers:?}");
    assert_eq!(numbers, [1, 2, 3, 4, 5, 6]);
    assert_eq!(driver.work(work).unwrap().work.records.read_marks.len(), before);
    let no_project = looking.look(&driver, work::Time(START), (WorkNumber(1), None), &request, None);
    assert!(
        no_project.contains("unavailable") && !no_project.contains("message 1"),
        "{no_project}"
    );
}

#[test]
fn numbered_text_labels_blank_lines_and_keeps_the_exact_version() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let (item, _) = add(&mut driver, ("Own item", "trial", "One\r\n\r\n三"), &[root], &[]);
    let views = serde_json::json!([{"text": item.0, "block": "request", "numbered": true}]);
    let result = look(&driver, &looking(|_| {}), START, "trial", &views.to_string());
    for expected in ["version 1", "1 | One", "2 | ", "3 | 三"] {
        assert!(result.contains(expected), "{expected:?}: {result}");
    }
}

#[test]
fn message_filters_that_cannot_fit_in_a_continuation_are_refused() {
    use store::Storage;
    let (dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let work = driver.work_of_item(root).unwrap();
    drop(driver);
    let mut store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut kept = store.load(work).unwrap();
    let flow = repo_flows::home();
    for n in 1..=129 {
        engine::handle(
            &flow,
            &mut kept,
            work::Time(START + n).into(),
            engine::Event::Talked {
                who: work::talk::Who::Owner,
                to: work::talk::Who::Architect,
                after: 0,
                text: "Recorded message.".into(),
            },
        )
        .unwrap();
    }
    store.save(work, &kept).unwrap();
    let driver = driver_over(store);
    let looking = looking(|_| {});
    let small = look(
        &driver,
        &looking,
        START + S,
        "trial",
        r#"[{"messages":0,"sender":"a different line"}]"#,
    );
    assert!(
        first_view(&small).starts_with("Message directory incomplete. Next:"),
        "{small}"
    );
    let input = serde_json::json!([{"messages": 0, "sender": "x".repeat(16_384)}]).to_string();
    let result = look(&driver, &looking, START + S, "trial", &input);
    assert!(result.contains("Shorten the role filters"), "{}", first_view(&result));
}

/// A flow whose editing line takes agents' messages, with a check of the lot, a look and a merge after it, the lot's
/// block in the words of the repository.
fn checked_flow() -> flow::Compiled {
    let engine = |act: &str, watches: &str, outputs: &str| {
        format!("title = '{act}'\nkind = 'engine'\nact = '{act}'\nwatches = {watches}\noutputs = {outputs}\n")
    };
    let check = engine("check", "['mended', 'lot', 'looked']", "['verdict']") + "takes_turn = true";
    let look = engine("landable", "['verdict']", "['looked']") + "requires = { verdict = 'yes' }";
    let land = engine("merge", "['verdict']", "['merged']") + "takes_turn = true\nrequires = { verdict = 'yes' }";
    let source = flow::Source {
        flow: "name = 'checked'\norder = ['mend', 'check', 'look', 'land']\n[limits]\nruns = 2\nreturns = 2\ncalls = 3\nleaves = 3"
            .into(),
        files: test_support::texts(&[
            ("lines/engineer.toml", ""),
            ("blocks/start.toml", "from = 'start'\nwrites = { text = 'Started.' }"),
            ("blocks/mended.toml", ""),
            ("blocks/lot.toml", include_str!("../../../../../flow/data/lot.toml")),
            ("blocks/verdict.toml", "values = ['yes', 'held']"),
            ("blocks/looked.toml", ""),
            ("blocks/merged.toml", "shown = true"),
            ("../agents/acts/merge.toml", "ends_work = true"),
            (
                "../data/of_a_line/agent_messages.toml",
                include_str!("../../../../../flow/data/of_a_line/agent_messages.toml"),
            ),
        ]),
        cells: test_support::texts(&[
            (
                "mend",
                "title = 'Mend'\nkind = 'agent'\nline = 'engineer'\ntask = 'Mend it.'\nwatches = ['start', 'engineer_agent_messages']\noutputs = ['mended']\n[kinds]\nstart = 'last_and_latest'\nengineer_agent_messages = { new_entries = 3 }",
            ),
            ("check", &check),
            ("look", &look),
            ("land", &land),
        ]),
    };
    let mut has = crate::routes::trial_has_with_messages(&source);
    has.sources.insert(driver::lot::LOT.to_string());
    has.acts.extend(["check".to_string(), "landable".to_string()]);
    flow::compile(&source, &has).expect("the flow compiles")
}

// Fails where the architect is shown no merge check, or the wrong one, beside an item of its project: in the item's
// view, in its recipients, or in the item's conversation.
#[tokio::test(start_paused = true)]
async fn an_architect_is_shown_a_running_and_a_passed_merge_check_wherever_it_looks_before_asking_for_work() {
    use service::{Message, ScopeAct, Scripted, Service, TokioClock};

    let store = crate::routes::with_account_in_use(Store::in_memory().unwrap(), "claude");
    let mut carriers = Scripted::new(crate::routes::trial_script()).carriers(&projects());
    let mut tools = repo_flows::beside().tools;
    carriers.conversation_tool = tools.remove("conversation");
    carriers.acting = Some(std::sync::Arc::new(service::Acting {
        tool: tools.remove("act").unwrap(),
        levels: levels(),
    }));
    carriers.views = Some(std::sync::Arc::new(looking(|_| {})));
    carriers.slots = project_slots(3);
    let (mut service, _inbox) = Service::open(
        Box::new(store),
        vec![checked_flow(), keeper_flow(32)],
        carriers,
        std::sync::Arc::new(TokioClock::new(work::Time(START))),
        driver::Launch::new("test", &["claude"]),
    )
    .unwrap();
    let add = |service: &mut Service, flow: &str, under: Option<ItemNumber>| {
        let (reply, mut result) = tokio::sync::oneshot::channel();
        service
            .take(Message::Add {
                item: driver::NewItem {
                    title: flow.into(),
                    project: "trial".into(),
                    default_level: "2".into(),
                    root: under.is_none(),
                    under: under.into_iter().collect(),
                    flow: flow.into(),
                    ..driver::NewItem::default()
                },
                by: work::Actor::Owner,
                reply,
            })
            .unwrap();
        let (item, work, _) = result.try_recv().unwrap().unwrap();
        (item, work)
    };
    let (root, architect) = add(&mut service, "keeper", None);
    let (item, work) = add(&mut service, "checked", Some(root));
    for open in [item, root] {
        let (reply, mut result) = tokio::sync::oneshot::channel();
        service
            .take(Message::Scope {
                act: ScopeAct::Open(open),
                by: work::Actor::Owner,
                reply,
            })
            .unwrap();
        result.try_recv().unwrap().unwrap();
    }
    let event = |service: &mut Service, work, event| service.take(Message::Happened { work, event }).unwrap();
    let round = |service: &Service, work| {
        (service.driver().pending().into_iter())
            .find_map(|todo| match todo.effect {
                engine::Effect::Round { run, .. } if todo.work == work => Some(run),
                _ => None,
            })
            .unwrap_or_else(|| {
                panic!(
                    "a round of {work:?} is due: {:?}",
                    service.driver().view(work).map(|view| view.decision)
                )
            })
    };
    let returns = |service: &mut Service, work, came| {
        let run = round(service, work);
        let spent = engine::Spent::NOTHING;
        event(service, work, engine::Event::Returned { run, came, spent });
    };
    let hands_in = |block: &str, value: Option<&str>| {
        engine::Came::hands_in(vec![engine::Handed {
            block: block.into(),
            content: "Done.".to_string(),
            matters: true,
            value: value.map(str::to_string),
        }])
    };
    // What each of the four gives now: the item's view, its recipients, the conversation the architect asks for, and
    // the view that comes by itself with a message about the item.
    let shown = |service: &mut Service| {
        let views = [
            serde_json::json!([{"item": item.0}]),
            serde_json::json!([{"item": item.0, "part": "recipients"}]),
        ]
        .map(|views| look(service.driver(), &looking(|_| {}), START, "trial", &views.to_string()));
        let ask = work::Ask::Tool {
            name: "conversation".into(),
            input: serde_json::json!({"item": item.0, "before": 0}).to_string(),
        };
        returns(service, architect, engine::Came::asks(vec![ask]));
        let kept = service.driver().work(architect).unwrap();
        let halted = kept.work.records.halted.iter().next_back().expect("the call is kept");
        let conversation = kept.work.results[&halted.halt].read().unwrap().to_string();
        let [asked, recipients] = views;
        let asking = (WorkNumber(1), Some("trial"));
        let attached = looking(|_| {}).item(service.driver(), work::Time(START), asking, item);
        [asked, recipients, conversation, attached]
    };
    let then = " Requests can interrupt merging. Edits need rechecking. Send required fixes now. Put later work in an \
                item now, so this work can land first.";

    returns(&mut service, work, hands_in("mended", None));
    let (waiting_item, waiter) = add(&mut service, "checked", Some(root));
    let (reply, mut result) = tokio::sync::oneshot::channel();
    service
        .take(Message::Scope {
            act: ScopeAct::Open(waiting_item),
            by: work::Actor::Owner,
            reply,
        })
        .unwrap();
    result.try_recv().unwrap().unwrap();
    returns(&mut service, waiter, hands_in("mended", None));
    let call_of = |service: &mut Service, caller, tool: &str, input: serde_json::Value| {
        returns(
            service,
            caller,
            engine::Came::asks(vec![work::Ask::Tool {
                name: tool.into(),
                input: input.to_string(),
            }]),
        );
        let kept = service.driver().work(caller).unwrap();
        let halt = kept.work.records.halted.iter().next_back().unwrap().halt;
        kept.work.results[&halt].read().unwrap().to_string()
    };
    let act = |service: &mut Service, acts: serde_json::Value| {
        call_of(
            service,
            architect,
            "act",
            serde_json::json!({"why":"Coordinate CI.","acts":acts}),
        )
    };
    let notice =
        |service: &mut Service| call_of(service, architect, "look", serde_json::json!([{"project_notice":true}]));
    let control = |service: &Service| {
        let driver = service.driver();
        let pending = driver
            .pending()
            .into_iter()
            .filter(|todo| [work, waiter].contains(&todo.work))
            .collect::<Vec<_>>();
        let turns = driver
            .turn_spans()
            .into_iter()
            .filter(|(_, number, _)| [work, waiter].contains(number))
            .collect::<Vec<_>>();
        (
            [work, waiter].map(|number| driver.view(number).unwrap()),
            pending,
            turns,
        )
    };
    let before = control(&service);
    assert!(before.1.iter().any(|todo| todo.work == work
        && matches!(&todo.effect,
            engine::Effect::Round {cell, ..} if cell.as_str() == "check"
        )));
    assert!(before.1.iter().all(|todo| todo.work != waiter));
    assert!(before.2.iter().any(|(_, number, spans)| {
        *number == waiter
            && spans
                .last()
                .is_some_and(|span| span.until.is_none() && matches!(span.stand, work::Stand::Wants { .. }))
    }));
    let original = "Batch CI requests.  ";
    assert!(act(&mut service, serde_json::json!([{"publish_notice":original}])).contains("Every act was made."));
    assert_eq!(control(&service), before, "publication changed the check or the wait");
    let shown_notice = notice(&mut service);
    let active = service.driver().project_notice("trial").unwrap();
    assert!(shown_notice.contains("Project notice revision 1"), "{shown_notice}");
    assert!(shown_notice.contains(&format!("{original}\n")), "{shown_notice}");
    for refused in [
        serde_json::json!({"publish_notice":" "}),
        serde_json::json!({"publish_notice":"x".repeat(4097)}),
        serde_json::json!({"publish_notice":"Other.","project":"other"}),
        serde_json::json!({"withdraw_notice":1}),
    ] {
        let result = act(
            &mut service,
            serde_json::json!([{"publish_notice":"Must not land."},refused]),
        );
        assert!(result.contains("Nothing was done"), "{result}");
        assert_eq!(service.driver().project_notice("trial").unwrap(), active);
        assert_eq!(control(&service), before);
    }
    assert!(
        act(
            &mut service,
            serde_json::json!([{"publish_notice":"Replace the notice."}])
        )
        .contains("Every act was made.")
    );
    assert_eq!(control(&service), before, "replacement changed the check or the wait");
    let replaced = notice(&mut service);
    assert!(replaced.contains("Project notice revision 2") && replaced.contains("Replace the notice."));
    assert!(act(&mut service, serde_json::json!([{"withdraw_notice":2}])).contains("Every act was made."));
    assert!(notice(&mut service).contains("There is no active project notice."));
    assert_eq!(control(&service), before, "withdrawal changed the check or the wait");
    let running = format!("Merge check running.{then}");
    for view in shown(&mut service) {
        assert_eq!(view.matches(&running).count(), 1, "{view}");
    }
    let views = serde_json::json!([{"item": item.0}, {"item": item.0, "part": "recipients"}]);
    let other = look(service.driver(), &looking(|_| {}), START, "other", &views.to_string());
    assert!(!other.contains("Merge check"), "{other}");

    // An active project notice still allows a targeted request and reply on the waiting work.
    assert!(
        act(
            &mut service,
            serde_json::json!([{"publish_notice":"Keep the current check going."}])
        )
        .contains("Every act was made.")
    );
    let request = "Tell me whether the proof is ready.";
    assert!(
        act(
            &mut service,
            serde_json::json!([{"talk":waiting_item.to_string(),"to":"engineer","after":0,"text":request}])
        )
        .contains("Every act was made.")
    );
    let kept = service.driver().work(waiter).unwrap();
    let mut sim = context::sim::Sim::of(kept.flow.clone(), repo_flows::beside());
    sim.work = kept.work.clone();
    let receiving = sim.round().expect("the targeted request runs the engineer");
    assert_eq!(receiving.cell.as_str(), "mend");
    let input = sim.enter(&receiving, true);
    assert!(input.text.contains(request), "{}", input.text);
    let reply = "The proof is ready.";
    let sent = call_of(
        &mut service,
        waiter,
        "conversation",
        serde_json::json!({"to":"architect","text":reply}),
    );
    assert!(sent.contains("architect"), "{sent}");
    let kept = service.driver().work(waiter).unwrap();
    let delivered = work::talk::message(kept.work, 2).unwrap();
    assert_eq!(delivered.to, work::talk::Who::Architect);
    assert_eq!(delivered.text, reply);
    assert_eq!(service.driver().project_notice("trial").unwrap().unwrap().revision, 4);

    let run = round(&service, work);
    let check = work::LotCheck {
        run,
        works: vec![work.0],
        commit: "c0ffee".to_string(),
        judged: "c0ffee".to_string(),
        outcome: work::LotOutcome::Passed,
        steps: 1,
    };
    event(&mut service, work, engine::Event::LotChecked { check });
    returns(&mut service, work, hands_in("verdict", Some("yes")));
    let passed = format!("Merge check passed, awaiting merge.{then}");
    for view in shown(&mut service) {
        assert_eq!(view.matches(&passed).count(), 1, "{view}");
    }

    // The merge under way takes no request, and nothing is said of the check.
    returns(&mut service, work, engine::Came::hands_in(Vec::new()));
    let ran = engine::Event::Ran {
        run: round(&service, work),
        attempt: 1,
        on: opus(),
    };
    event(&mut service, work, ran);
    for view in shown(&mut service) {
        assert!(!view.contains("Merge check"), "{view}");
    }
}

fn keeper_flow(calls: u32) -> flow::Compiled {
    let source = flow::Source {
        flow: format!(
            "name = 'keeper'\nroot = true\norder = ['keep']\n[limits]\nruns = 2\nreturns = 2\ncalls = {calls}\nleaves = 3"
        ),
        files: test_support::texts(&[
            ("lines/keeper.toml", ""),
            ("blocks/start.toml", "from = 'start'\nwrites = { text = 'Started.' }"),
        ]),
        cells: test_support::texts(&[(
            "keep",
            "title = 'Keep'\nkind = 'agent'\nline = 'keeper'\ntask = 'Keep the items.'\nwatches = ['start']\n[kinds]\nstart = 'last_and_latest'",
        )]),
    };
    flow::compile(&source, &trial_has(&source)).unwrap()
}

#[test]
fn a_numbered_continuation_guides_an_attributed_insert_and_can_still_read_the_old_version() {
    let dir = tempfile::tempdir().unwrap();
    let store = crate::routes::with_account_in_use(Store::open(dir.path().join("store.sqlite")).unwrap(), "claude");
    let mut driver = driver_over_with(store, [keeper_flow(3)]);
    let (root, architect, _, _) = driver
        .add(
            work::Time(START),
            driver::NewItem {
                title: "Keep the project".into(),
                project: "trial".into(),
                flow: "keeper".into(),
                default_level: "2".into(),
                root: true,
                ..driver::NewItem::default()
            },
            &work::Actor::Owner,
        )
        .unwrap();
    let text = format!("First\r\n\r\n{}锚\r\nLast", "长".repeat(60));
    let (item, work) = add(&mut driver, ("Own item", "trial", &text), &[root], &[]);
    let bound = 250;
    let numbered_view = looking(|bounds| bounds.text = bound);
    let request =
        |numbered| serde_json::json!([{"text": item.0, "block": "request", "numbered": numbered}]).to_string();
    let first = look(&driver, &numbered_view, START, "trial", &request(true));
    assert!(first.contains("1 | First\r\n2 | \r\n"), "{first}");
    assert!(!first.contains("锚"), "{first}");
    let old_page = asked_in(first_view(&first)).expect("the first page is cut");
    let mut page = first;
    let mut saw_continued = false;
    let mut target = None;
    let mut reconstructed = String::new();
    let mut completed = false;
    for _ in 0..10 {
        let view = first_view(&page);
        assert!(view.len() <= bound, "{view}");
        assert!(view.contains("version 1 of"), "{view}");
        saw_continued |= view.contains("3 (continued) | ");
        if view.contains("锚") {
            let found = view.lines().find(|line| line.ends_with("锚")).unwrap();
            let line = found.split_once(" (continued) | ").unwrap().0.parse::<u64>().unwrap();
            let version = view
                .split_once("version ")
                .unwrap()
                .1
                .split_once(" of ")
                .unwrap()
                .0
                .parse::<u64>()
                .unwrap();
            target = Some((version, line));
        }
        let next = asked_in(view);
        let displayed = view.split_once('\n').unwrap().1.split("(Cut here,").next().unwrap();
        let mut bytes = displayed
            .split_inclusive('\n')
            .map(|line| line.split_once(" | ").expect("each fragment has a line number").1)
            .collect::<String>();
        let Some(next) = next else {
            reconstructed.push_str(&bytes);
            completed = true;
            break;
        };
        let request: Value = serde_json::from_str(&next).unwrap();
        let from = request[0]["from"].as_u64().unwrap() as usize;
        assert!(text.is_char_boundary(from));
        assert_ne!(
            text.as_bytes().get(from.saturating_sub(1)..=from),
            Some(b"\r\n".as_slice())
        );
        assert_eq!(request[0]["numbered"], true);
        assert_eq!(request[0]["version"], 1);
        if !text[..from].ends_with('\n') {
            assert_eq!(
                bytes.pop(),
                Some('\n'),
                "a partial displayed line ends before the cut notice"
            );
        }
        assert_eq!(from, reconstructed.len() + bytes.len(), "{view}");
        assert_eq!(bytes, text[reconstructed.len()..from], "{view}");
        reconstructed.push_str(&bytes);
        page = look(&driver, &numbered_view, START + S, "trial", &next);
    }
    assert!(saw_continued, "{page}");
    assert!(completed, "{page}");
    assert_eq!(reconstructed, text);
    let total = 3300;
    let (large, _) = add(
        &mut driver,
        ("Full text for another item", "trial", &"Another line.\n".repeat(320)),
        &[root],
        &[],
    );
    let mixed = serde_json::json!([
        {"text":item.0,"block":"request","numbered":true},
        {"item":item.0,"part":"recipients"},
        {"item":large.0,"part":"card"}
    ]);
    let combined = look(
        &driver,
        &looking(|bounds| {
            bounds.total = total;
            bounds.text = bound
        }),
        START,
        "trial",
        &mixed.to_string(),
    );
    let card = combined.split("\n## ").nth(3).expect("the card view has room to run");
    assert!(
        combined.len() <= total
            && combined.contains("1 | First")
            && combined.contains("Available recipients:")
            && card.contains("Another line.")
            && asked_in(card).is_some(),
        "{combined}"
    );
    let (version, line) = target.expect("the target was found");
    assert_eq!((version, line), (1, 3));
    let input = serde_json::json!({"why":"Complete the request.","acts":[{
        "change":item.to_string(), "insert":{"block":"request", "version":version, "after_line":line, "text":"追加"}
    }]})
    .to_string();
    crate::routes::open_work(&mut driver, work::Time(START + 2 * S), architect);
    let run = driver
        .pending()
        .into_iter()
        .find_map(|todo| match todo.effect {
            engine::Effect::Round { run, .. } if todo.work == architect => Some(run),
            _ => None,
        })
        .expect("the architect has a round");
    happened(
        &mut driver,
        START + 2 * S,
        architect,
        engine::Event::Ran {
            run,
            attempt: 1,
            on: opus(),
        },
    );
    happened(
        &mut driver,
        START + 2 * S,
        architect,
        engine::Event::Returned {
            run,
            came: engine::Came::asks(vec![work::Ask::Tool {
                name: "act".into(),
                input: input.clone(),
            }]),
            spent: engine::Spent::NOTHING,
        },
    );
    let call = driver.work(architect).unwrap().work.records.halted.last().unwrap().halt;
    let acting = service::Acting {
        tool: repo_flows::beside().tools.remove("act").unwrap(),
        levels: levels(),
    };
    let read = service::act_tool::read(&acting, &input, "trial").unwrap();
    let (batched, _) = driver
        .act_batch(
            work::Time(START + 2 * S),
            (architect, call),
            &read.why,
            read.acts.clone(),
            &Default::default(),
            |result| service::act_tool::result(&acting, &read, result),
        )
        .unwrap();
    assert!(batched.made(), "{batched:?}");
    let kept = driver.work(work).unwrap();
    let block = decide::BlockId::from("request");
    let at = kept.work.records.place(&block, 2).unwrap();
    let expected = format!("First\r\n\r\n{}锚\r\n追加\r\nLast", "长".repeat(60));
    assert_eq!(&*kept.work.content(&block, at).unwrap().unwrap(), expected);
    assert!(matches!(
        kept.work.acted_for(at).unwrap().by,
        work::Actor::Architect { .. }
    ));
    let raw = look(&driver, &looking(|_| {}), START + 2 * S, "trial", &request(false));
    assert!(raw.contains("version 2 of 2") && raw.ends_with(&expected), "{raw}");
    let pinned = look(&driver, &numbered_view, START + 2 * S, "trial", &old_page);
    assert!(
        pinned.contains("version 1 of 2") && !pinned.contains("追加"),
        "{pinned}"
    );
}

// A question the architect took back is read with that and the reason, not as one the owner still owes an answer.
// Fails where the talk gives the question alone.
#[test]
fn an_items_talk_says_a_withdrawn_question_with_its_reason() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (a, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user."),
        &[trial],
        &[],
    );
    let architect = work::Acted::by(work::Actor::Architect {
        project: "trial".to_string(),
        work: 1,
        run: decide::RunId(2),
        call: decide::HaltId(3),
    });
    let question = serde_json::from_value(serde_json::json!({
        "version": 1,
        "ask": "Which greeting?",
        "options": [
            {"does": "Say hello", "follows": "Short."},
            {"does": "Say good morning", "follows": "Longer."}
        ],
        "recommends": 1,
        "why": "Short reads well."
    }))
    .expect("the question reads");
    let events = [
        engine::Event::AskedInTalk { question },
        engine::Event::WithdrewInTalk {
            message: 1,
            reason: "Another answer settled it.".to_string(),
        },
    ];
    for (n, event) in (1..).zip(events) {
        driver
            .happened_by(work::Time(START + n * S), work, Some(&architect), event)
            .unwrap();
    }
    let input = format!(r#"[{{"item": {}, "part": "talk"}}]"#, a.0);
    let result = look(&driver, &looking(|_| {}), START + 100 * S, "trial", &input);
    assert!(
        result.contains("Which greeting? (withdrawn: Another answer settled it.)"),
        "{result}"
    );
}

// The view of an item gives its parts in the design's order, each worked out as the page works it out: the head, what
// it does now, its talk numbered, the card's request, its other blocks with who wrote them, what depends on it, marking
// another project's item, its open questions, none here, its course, its pull request, none, and its runs; and its
// talk asked on its own from a byte goes on from there. Fails where a part is missing or out of order, or where a part
// asked from a byte gives what stands before it.
#[test]
fn an_items_view_gives_its_parts_in_order_and_a_part_asked_from_a_byte_goes_on_from_there() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let (a, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user, please."),
        &[trial],
        &[],
    );
    let (b, _) = add(&mut driver, ("Use the greeting", "other", "Use it."), &[other], &[a]);
    let talked = |who, after, text: &str| engine::Event::Talked {
        to: if who == work::talk::Who::Owner {
            work::talk::Who::Architect
        } else {
            work::talk::Who::Owner
        },
        who,
        after,
        text: text.to_string(),
    };
    let owner = work::Acted::by(work::Actor::Owner);
    let session = work::Acted::by(work::Actor::Session("architect".to_string()));
    let architect = work::Acted::by(work::Actor::Architect {
        project: "trial".to_string(),
        work: 1,
        run: decide::RunId(2),
        call: decide::HaltId(3),
    });
    for (n, actor, side, after, text) in [
        (1, Some(&owner), work::talk::Who::Owner, 0, "Is this the right order?"),
        (2, Some(&session), work::talk::Who::Architect, 1, "Yes, it is."),
        (
            3,
            Some(&architect),
            work::talk::Who::Architect,
            1,
            "The plan can go on.",
        ),
        (
            4,
            None,
            work::talk::Who::Architect,
            1,
            "A message from before authors were kept.",
        ),
    ] {
        driver
            .happened_by(work::Time(START + n * S), work, actor, talked(side, after, text))
            .unwrap();
    }
    planned(&mut driver, START + 5 * S, work);
    let looking = looking(|_| {});
    let now = START + 100 * S;
    let result = look(&driver, &looking, now, "trial", &format!(r#"[{{"item": {}}}]"#, a.0));
    assert!(result.starts_with("Worked out at 2026-11-10T00:01:40Z."), "{result}");
    let view = first_view(&result);
    let head = format!(
        "#{} \"Write the greeting\": project trial, level 2, flow trial, tags none. Added by ",
        a.0
    );
    assert!(view.starts_with(&head), "{view}");
    let parts = [
        "\nNow: ",
        "\nTalk, 4 messages:\n- 1. the owner at 2026-11-10T00:00:01Z (1m 39s ago), having read to 0: owner to architect: Is this",
        "\n- 2. the session architect at ",
        "having read to 1: architect to owner: Yes, it is.",
        "\n- 3. the architect of trial at ",
        "\n- 4. someone who was not kept at ",
        "\nCard:\n### request, version 1, by ",
        "\nGreet the user, please.",
        "\nOther blocks:\n",
        "- plan: 1 versions, the latest 9 characters, by plan in run ",
        "\nDepends on:\n- none\nDepended on by:\n",
        &format!("- #{} \"Use the greeting\", of other", b.0),
        "\nOpen questions:\n- none",
        "\nCourse, ",
        "added, by the owner",
        "request written, by the owner",
        "\nPull request: none.\nFiles changed: not known",
        "\nRuns, ",
        ", plan: finished at ",
    ];
    let mut from = 0;
    for part in parts {
        let at = view[from..]
            .find(part)
            .unwrap_or_else(|| panic!("{part:?} is not after byte {from}: {view}"));
        from += at + part.len();
    }
    // The talk asked on its own, whole, and then from the byte of its second message on.
    let talk = |from: usize| {
        let input = format!(r#"[{{"item": {}, "part": "talk", "from": {from}}}]"#, a.0);
        look(&driver, &looking, now, "trial", &input)
    };
    let whole = talk(0);
    let whole = first_view(&whole);
    let body = whole.strip_prefix("Talk, 4 messages:\n").expect("the talk's head");
    let second = body.find("- 2. ").expect("the second message");
    let on = talk(second);
    let on = first_view(&on);
    assert!(
        on.starts_with("Talk, 4 messages:\n- 2. the session architect at "),
        "{on}"
    );
    assert!(!on.contains("Is this the right order?"), "{on}");
}

// A card datum longer than the bound of a datum is cut there, saying how many bytes are left and the part that gives
// the rest, so that the talk before it is given whole and the parts after it still have room; asked from there, the
// card goes on where the cut was. Fails where the card pushes the talk or the later parts out, passes its bound, or
// where the rest is asked from another byte.
#[test]
fn a_long_card_datum_is_cut_at_its_bound_after_the_whole_talk_and_the_rest_is_asked_from_there() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let request: String = (1..=600)
        .map(|n| format!("Line {n:03} of the request, which is long enough to be cut.\n"))
        .collect();
    let (a, work) = add(&mut driver, ("Write the greeting", "trial", &request), &[trial], &[]);
    let said = engine::Event::Talked {
        to: work::talk::Who::Architect,
        who: work::talk::Who::Owner,
        after: 0,
        text: "Is this the right order?".to_string(),
    };
    happened(&mut driver, START + S, work, said);
    let looking = looking(|_| {});
    let datum = tool().bounds.expect("the file gives bounds").datum;
    let now = START + 10 * S;
    let result = look(&driver, &looking, now, "trial", &format!(r#"[{{"item": {}}}]"#, a.0));
    let view = first_view(&result);
    let talk = view.find("Is this the right order?").expect("the talk is given");
    let card = view.find("\nCard:\n").expect("the card is given");
    assert!(talk < card, "{view}");
    let given = &view[card..];
    let (piece, note) = given.split_once("\n(Cut here, ").expect("the card is cut");
    assert!(piece.len() <= datum + "\nCard:\n".len(), "{} bytes", piece.len());
    assert!(view.contains("\nOther blocks:\n"), "{view}");
    let next = asked_in(note).expect("the cut asks for the rest");
    let asked: Value = serde_json::from_str(&next).unwrap();
    assert_eq!(asked[0]["part"].as_str(), Some("card"), "{next}");
    let rest = look(&driver, &looking, now, "trial", &next);
    let rest = first_view(&rest);
    assert!(piece.contains("Line 001 ") && !rest.contains("Line 001 "), "{rest}");
    assert!(!piece.contains("Line 300 ") && rest.contains("Line 300 "), "{rest}");
}

// An item of another project than the asking work's gives no talk and no remark: its head says so, and its talk, asked
// on its own, says it again and gives no message; its title is marked with its project wherever another view names it.
// Fails where a message of another project's talk is given to the architect of this one.
#[test]
fn an_item_of_another_project_gives_no_talk_and_says_so() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (a, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user, please."),
        &[trial],
        &[],
    );
    let said = engine::Event::Talked {
        to: work::talk::Who::Architect,
        who: work::talk::Who::Owner,
        after: 0,
        text: "Keep this between us.".to_string(),
    };
    happened(&mut driver, START + S, work, said);
    let looking = looking(|_| {});
    let not_own = "Its talk and the remarks on its questions are not given: it is of another project.";
    for input in [
        format!(r#"[{{"item": {}}}]"#, a.0),
        format!(r#"[{{"item": {}, "part": "talk"}}]"#, a.0),
    ] {
        let result = look(&driver, &looking, START + 10 * S, "other", &input);
        assert!(result.contains(not_own), "{result}");
        assert!(!result.contains("Keep this between us."), "{result}");
    }
    let own = look(
        &driver,
        &looking,
        START + 10 * S,
        "trial",
        &format!(r#"[{{"item": {}}}]"#, a.0),
    );
    assert!(own.contains("Keep this between us.") && !own.contains(not_own), "{own}");
    let tree = look(
        &driver,
        &looking,
        START + 10 * S,
        "other",
        &format!(r#"[{{"items": {}}}]"#, a.0),
    );
    assert!(
        tree.contains(&format!("- #{} \"Write the greeting\", of trial: ", a.0)),
        "{tree}"
    );
}

// Automatic context gives the same bounded work details as an explicit item view.
// Only a deliberate read can include the talk. Another project's talk stays private.
#[test]
fn an_item_named_by_an_entry_is_given_as_the_view_gives_it_to_the_asking_works_project_or_to_another() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (a, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user, please."),
        &[trial],
        &[],
    );
    let said = engine::Event::Talked {
        to: work::talk::Who::Architect,
        who: work::talk::Who::Owner,
        after: 0,
        text: "Keep this between us.".to_string(),
    };
    happened(&mut driver, START + S, work, said);
    let looking = looking(|_| {});
    let now = START + 10 * S;
    let request = serde_json::json!([{ "item": a.0 }]).to_string();
    let given = |project: &str| looking.item(&driver, work::Time(now), (WorkNumber(1), Some(project)), a);
    let own = given("trial");
    assert!(own.starts_with("Worked out at 2026-11-10T00:00:10Z."), "{own}");
    assert!(
        own.contains("Write the greeting") && !own.contains("Keep this between us."),
        "{own}"
    );
    let explicit = look(&driver, &looking, now, "trial", &request);
    assert!(explicit.contains("Keep this between us."), "{explicit}");
    assert_eq!(given("other"), look(&driver, &looking, now, "other", &request));
    let not_own = "Its talk and the remarks on its questions are not given: it is of another project.";
    let other = given("other");
    assert!(
        other.contains(not_own) && !other.contains("Keep this between us."),
        "{other}"
    );
}

// A text past the bound of its view is cut, saying how many bytes are left and the view that gives the rest; asked by
// that view, the next piece goes on where the first ended, and the pieces together are the version whole. Fails where a
// piece passes the bound, where a byte is lost or given twice between pieces, or where a cut says a wrong count.
#[test]
fn a_view_past_its_bound_is_cut_and_says_how_to_go_on_and_the_next_request_goes_on_from_there() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let request: String = (1..=200)
        .map(|n| format!("Line {n:03} of the request, which is long enough to be cut into pieces.\n"))
        .collect();
    let (a, _) = add(&mut driver, ("Write the greeting", "trial", &request), &[trial], &[]);
    let looking = looking(|bounds| bounds.text = 3000);
    let mut input = format!(r#"[{{"text": {}, "block": "request"}}]"#, a.0);
    let mut pieces = String::new();
    for asked in 1.. {
        assert!(asked < 20, "the pieces end");
        let result = look(&driver, &looking, START + 10 * S, "trial", &input);
        let view = first_view(&result);
        assert!(view.len() <= 3000, "{} bytes", view.len());
        let (head, body) = view.split_once('\n').expect("a head");
        let size = request.len();
        assert!(
            head.starts_with(&format!(
                "`request` of #{} \"Write the greeting\", version 1 of 1, by ",
                a.0
            )) && head.ends_with(&format!(", {size} bytes:")),
            "{head}"
        );
        let Some((piece, note)) = body.rsplit_once("\n(Cut here, ") else {
            pieces.push_str(body);
            break;
        };
        pieces.push_str(piece);
        let next = asked_in(note).expect("the cut asks for the rest");
        let from = serde_json::from_str::<Value>(&next).unwrap()[0]["from"]
            .as_u64()
            .expect("a byte") as usize;
        assert_eq!(from, pieces.len(), "the rest is asked from where the piece ended");
        assert!(
            note.starts_with(&format!("{} more bytes: ask `", size - from)),
            "{note}"
        );
        input = next;
    }
    assert_eq!(pieces, request.trim_end());
}

// A request of more views than one request holds runs the first ten and names the rest; and views past the bytes one
// request gives are not run and are named, the result within that bound. Fails where a view past either bound is run,
// or dropped unnamed.
#[test]
fn a_request_past_ten_views_or_past_its_bytes_names_what_it_did_not_run() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let request: String = (1..=200).map(|n| format!("Line {n:03} of a long request.\n")).collect();
    let (a, _) = add(&mut driver, ("Write the greeting", "trial", &request), &[trial], &[]);
    let looking_all = looking(|_| {});
    let twelve = format!("[{}]", [r#"{"items": 0}"#; 12].join(", "));
    let result = look(&driver, &looking_all, START, "trial", &twelve);
    assert_eq!(result.matches("\n## ").count(), 10, "{result}");
    let view = named(r#"{"items": 0}"#);
    assert!(
        result.ends_with(&format!(
            "Not run, as one request gives at most 10 views: {view}, {view}."
        )),
        "{result}"
    );
    let looking = looking(|bounds| {
        bounds.total = 7000;
        bounds.text = 4000;
    });
    let texts = [
        format!(r#"{{"text": {}, "block": "request"}}"#, a.0),
        format!(r#"{{"text": {}, "block": "request", "from": 100}}"#, a.0),
        format!(r#"{{"item": {}}}"#, a.0),
    ];
    let result = look(&driver, &looking, START, "trial", &format!("[{}]", texts.join(", ")));
    assert!(result.len() <= 7000, "{} bytes: {result}", result.len());
    assert_eq!(result.matches("\n## ").count(), 2, "{result}");
    let not_run = format!(
        "Not run, as the views before them came to the 7000 bytes one request gives: {}. Ask for them in another \
         request.",
        named(&texts[2])
    );
    assert!(result.ends_with(&not_run), "{result}");
}

// The tree draws an item two items wait for once, whole, under its main dependent, and points to it under the other;
// another project's item one of them depends on is pointed to, marked, where it is drawn whole; and past its bound the
// tree folds its deepest levels, each folded item saying the view of the tree under it, which gives what was folded.
// Fails where an item is drawn whole twice or nowhere, where a view of the tree passes its bound, or where a folded
// item cannot be reached.
#[test]
fn the_tree_draws_an_item_several_wait_for_once_points_to_it_elsewhere_and_folds_past_its_bound() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let (x, _) = add(&mut driver, ("Make the font", "other", "A font."), &[other], &[]);
    let (a, _) = add(&mut driver, ("Write the greeting", "trial", "Greet."), &[trial], &[x]);
    let (b, _) = add(&mut driver, ("Write the farewell", "trial", "Part."), &[trial], &[]);
    let (c, _) = add(&mut driver, ("Choose the words", "trial", "Words."), &[a, b], &[]);
    let (d, _) = add(&mut driver, ("List the words", "trial", "A list."), &[c], &[]);
    let main = driver.main_dependent(c).expect("the item has a main dependent");
    assert!(main == a || main == b, "{main}");
    let now = START + 60 * S;
    let looking_all = looking(|_| {});
    let result = look(&driver, &looking_all, now, "trial", r#"[{"items": 0}]"#);
    let view = first_view(&result);
    let lines: Vec<&str> = view.lines().collect();
    let item_line = |item: ItemNumber, title: &str| format!("- #{} \"{title}\": ", item.0);
    let whole_c: Vec<usize> = (0..lines.len())
        .filter(|at| lines[*at].contains(&item_line(c, "Choose the words")) && !lines[*at].contains(": drawn under "))
        .collect();
    assert_eq!(whole_c.len(), 1, "{view}");
    let main_title = if main == a {
        "Write the greeting"
    } else {
        "Write the farewell"
    };
    let pointer = format!(
        "{}drawn under #{} \"{main_title}\"",
        item_line(c, "Choose the words"),
        main.0
    );
    assert_eq!(lines.iter().filter(|line| line.contains(&pointer)).count(), 1, "{view}");
    let indent = |line: &str| line.len() - line.trim_start().len();
    let main_line = (lines.iter())
        .position(|line| line.contains(&item_line(main, main_title)))
        .expect("the main dependent's line");
    // Drawn whole under its main dependent, among the pointers beside it in that item's order: under the greeting,
    // after the pointer to the font, which the greeting came to depend on first.
    assert!(whole_c[0] > main_line, "{view}");
    let child = indent(lines[main_line]) + 2;
    assert_eq!(indent(lines[whole_c[0]]), child, "{view}");
    let before = &lines[main_line + 1..whole_c[0]];
    assert!(
        (before.iter()).all(|line| indent(line) == child && line.contains(": drawn under ")),
        "{view}"
    );
    let font = format!(
        "- #{} \"Make the font\", of other: drawn under #{} \"Deliver other\", of other",
        x.0, other.0
    );
    assert!(view.contains(&font), "{view}");
    assert_eq!(view.matches(&item_line(d, "List the words")).count(), 1, "{view}");
    // Bound one byte short of the whole tree, it folds, and each fold says the view that gives what it holds.
    let bound = view.len() - 1;
    let folding = looking(|bounds| bounds.items = bound);
    let result = look(&driver, &folding, now, "trial", r#"[{"items": 0}]"#);
    let folded = first_view(&result);
    assert!(folded.len() <= bound, "{} bytes", folded.len());
    assert!(!folded.contains(&item_line(d, "List the words")), "{folded}");
    let note = (folded.lines())
        .find(|line| line.contains("items under it folded: ask `"))
        .expect("a fold says how to ask for what it holds");
    let under = look(&driver, &looking_all, now, "trial", &asked_in(note).expect("a view"));
    assert!(under.contains(&item_line(d, "List the words")), "{under}");
}

/// A pull request open on the host of the project, updated at `updated`.
fn open_pull(number: u64, title: &str, branch: &str, draft: bool, updated: u64) -> OpenPull {
    OpenPull {
        own_main: false,
        branch_work: None,
        number,
        title: title.to_string(),
        url: format!("https://github.com/o/r/pull/{number}"),
        branch: branch.to_string(),
        draft,
        updated,
    }
}

/// A branch on the host, at a commit named by forty times this letter, the branch of this work where its name is one.
fn host_branch(name: &str, letter: char, work: Option<WorkNumber>) -> HostBranch {
    HostBranch {
        name: name.to_string(),
        commit: letter.to_string().repeat(40),
        work,
    }
}

// The view of the host gives each open pull request, the smallest number first, with its branch, how long the host has
// seen nothing happen to it and the item whose work keeps it as its own; then the branches with no pull request and no
// item, each with the start of its commit's name. A work's own branch and a branch a pull request is on are not among
// them; the branch of a work the driver does not hold is. Fails where a branch with an item or a pull request is
// listed, or where the item of a pull request is not named.
#[test]
fn the_view_of_the_host_gives_the_open_pull_requests_with_their_items_and_the_branches_no_item_has() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (a, work) = add(&mut driver, ("Write the greeting", "trial", "Greet."), &[trial], &[]);
    let pulled = engine::Event::Pulled {
        number: 12,
        url: "https://github.com/o/r/pull/12".to_string(),
    };
    happened(&mut driver, START + S, work, pulled);
    let now = START + 3 * 86_400 * S;
    let host = HostRead {
        project: "trial".to_string(),
        pulls: Ok(Some(vec![
            open_pull(13, "Try a farewell", "farewell", true, now - 2 * 86_400 * S),
            open_pull(12, "Greet the user", "greet", false, now - 3_600 * S),
        ])),
        branches: Ok(Some(vec![
            host_branch("farewell", 'f', None),
            host_branch("greet", 'a', None),
            host_branch("old-idea", 'b', None),
            host_branch("work-1-0a1b2c3d", 'c', Some(work)),
            host_branch("work-99-0a1b2c3d", 'd', Some(WorkNumber(99))),
        ])),
    };
    let looking = looking(|_| {});
    let result = look_hosted(&driver, &looking, now, &host, r#"[{"pulls": 0}]"#);
    assert_eq!(
        first_view(&result),
        format!(
            "Open pull requests of trial, as its host said now, 2:\n\
             - PR12 \"Greet the user\", branch greet, still for 1h 00m: continued by {a} \"Write the greeting\"\n\
             - PR13 \"Try a farewell\" (draft), branch farewell, still for 2d 00h: no item continues it\n\
             Branches of trial on its host with no pull request and no item, 2:\n\
             - old-idea, at bbbbbbbbbbbb\n\
             - work-99-0a1b2c3d, at dddddddddddd"
        )
    );
}

#[test]
fn a_new_open_pull_on_a_works_branch_is_shown_with_its_item_in_both_views() {
    let dir = in_memory_dir();
    let store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let mut source = crate::routes::placing_flow();
    source.files.insert(
        "blocks/running.toml".to_string(),
        include_str!("../../../../service/tests/trial/flow/blocks/running.toml").to_string(),
    );
    let placing = flow::compile(&source, &trial_has(&source)).unwrap();
    let mut driver = driver_over_with(store, [placing]);
    let trial = home(&mut driver, "trial");
    let new = driver::NewItem {
        title: "Write the greeting".to_string(),
        level: Some("2".to_string()),
        default_level: "2".to_string(),
        project: "trial".to_string(),
        flow: "placing".to_string(),
        continues: Some(store::Continues::Pull(9)),
        under: vec![trial],
        ..driver::NewItem::default()
    };
    let (item, work, _, _) = driver.add(work::Time(START), new, &work::Actor::Owner).unwrap();
    let branch = format!("work-{}-0a1b2c3d", work.0);
    let now = START + 4 * S;
    let mut replacement = open_pull(13, "Greet the user", &branch, true, now);
    replacement.own_main = true;
    replacement.branch_work = Some(work);
    let lookalike = format!("work-0{}-0a1b2c3d", work.0);
    let mut unrelated = open_pull(14, "A separate branch", &lookalike, false, now);
    unrelated.own_main = true;
    let mut second_current = open_pull(15, "Alternative greeting", &branch, false, now);
    second_current.own_main = true;
    second_current.branch_work = Some(work);
    let branch_read = HostRead {
        project: "trial".to_string(),
        pulls: Ok(Some(vec![second_current.clone(), replacement.clone()])),
        branches: Ok(None),
    };
    let retargeted = open_pull(12, "Greet users of the maintenance branch", &branch, false, now);
    let explicit = open_pull(9, "An explicitly continued change", "greet", false, now);
    let ineligible = open_pull(
        16,
        "An unrelated request on a branch of the same name",
        &branch,
        false,
        now,
    );
    let host = HostRead {
        project: "trial".to_string(),
        pulls: Ok(Some(vec![
            second_current,
            replacement,
            unrelated,
            retargeted,
            explicit,
            ineligible,
        ])),
        branches: Ok(Some(vec![host_branch(&branch, 'a', Some(work))])),
    };
    let looking = looking(|_| {});
    let pulls_query = r#"[{"pulls": 0}]"#;
    let unplaced = look_hosted(&driver, &looking, START, &host, pulls_query);
    let replacement_line = |view: &str| {
        view.lines()
            .find(|line| line.starts_with("- PR13 "))
            .expect("PR13 is listed")
            .to_string()
    };
    assert!(
        replacement_line(&unplaced).ends_with("no item continues it"),
        "{unplaced}"
    );
    let query = format!(r#"[{{"item": {}, "part": "pull"}}]"#, item.0);
    assert!(looking.pull_items(&driver, "trial", &query).is_empty());

    let todos = crate::routes::open_work(&mut driver, work::Time(START + S), work);
    let start = todos
        .into_iter()
        .find_map(|todo| match todo.effect {
            engine::Effect::Round { run, cell, .. } if todo.work == work && cell.0 == "place" => Some(run),
            _ => None,
        })
        .expect("placing the work was scheduled");
    happened(
        &mut driver,
        START + 2 * S,
        work,
        engine::Event::Returned {
            run: start,
            came: engine::Came::hands_in(vec![engine::Handed {
                block: decide::BlockId("place".to_string()),
                content: branch.clone(),
                matters: true,
                value: None,
            }]),
            spent: engine::Spent::NOTHING,
        },
    );
    let placed = driver.work(work).unwrap();
    assert!(driver::changes::placed(placed.flow, placed.work));
    happened(
        &mut driver,
        START + 3 * S,
        work,
        engine::Event::Pulled {
            number: 12,
            url: "https://github.com/o/r/pull/12".to_string(),
        },
    );
    driver
        .change(
            work::Time(now),
            Some("Wait for the benchmark."),
            &work::Actor::Owner,
            vec![(
                item,
                driver::Asked::Item(store::ItemChange::Hold(Some("Wait for the benchmark.".to_string()))),
            )],
        )
        .unwrap();
    let pull = look_hosted(&driver, &looking, now, &host, pulls_query);
    assert_eq!(looking.pull_items(&driver, "trial", &query), [work]);
    assert!(looking.pull_items(&driver, "other", &query).is_empty());
    let now_query = format!(r#"[{{"item": {}, "part": "now"}}]"#, item.0);
    assert!(looking.pull_items(&driver, "trial", &now_query).is_empty());
    let missing = r#"[{"item": 999, "part": "pull"}]"#;
    assert!(looking.pull_items(&driver, "trial", missing).is_empty());
    let details = look_hosted(&driver, &looking, now, &branch_read, &query);
    let combined_query = format!(r#"[{{"item": {}, "part": "pull"}}, {{"pulls": 0}}]"#, item.0);
    let combined = look_hosted(&driver, &looking, now, &host, &combined_query);
    assert!(combined.starts_with(&details), "{combined}");
    for number in [9, 12, 13, 15] {
        let line = pull
            .lines()
            .find(|line| line.starts_with(&format!("- PR{number} ")))
            .unwrap();
        assert!(
            line.ends_with(&format!("continued by {item} \"Write the greeting\"")),
            "{pull}"
        );
    }
    for number in [14, 16] {
        let line = pull
            .lines()
            .find(|line| line.starts_with(&format!("- PR{number} ")))
            .unwrap();
        assert!(line.ends_with("no item continues it"), "{pull}");
    }
    let current: Vec<_> = details
        .lines()
        .filter_map(|line| line.strip_prefix("Current pull request: "))
        .map(|line| line.split_once(',').unwrap().0)
        .collect();
    assert_eq!(current, ["PR13 (draft)", "PR15"], "{details}");
    assert!(details.contains("Previously recorded pull request: PR12"), "{details}");
    let unavailable = HostRead {
        project: "trial".to_string(),
        pulls: Err("the host did not answer".to_string()),
        branches: Ok(None),
    };
    let unknown = look_hosted(&driver, &looking, now, &unavailable, &query);
    assert!(
        unknown.contains("Current pull request: unknown. the host did not answer"),
        "{unknown}"
    );
    assert!(unknown.contains("Previously recorded pull request: PR12"), "{unknown}");
    let kept = driver.work(work).unwrap();
    assert_eq!(kept.item.hold.as_deref(), Some("Wait for the benchmark."));
    assert_eq!(kept.item.continues, Some(store::Continues::Pull(9)));
    assert_eq!(kept.work.pulls.last().unwrap().number, 12);
}

// What the host could not say is said with why, never as none: the open pull requests not known, and then every
// branch with no item, with or without a pull request; a host with no pull requests and no branches apart from the
// local repository says so; a host not read for the request is said not read; and the view takes no number but 0.
// Fails where what the host could not say is read as none.
#[test]
fn the_view_of_the_host_says_what_the_host_could_not_say_and_never_takes_it_for_none() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let looking = looking(|_| {});
    let refused = HostRead {
        project: "trial".to_string(),
        pulls: Err("HTTP 403: API rate limit exceeded".to_string()),
        branches: Ok(Some(vec![host_branch("greet", 'a', None)])),
    };
    let result = look_hosted(&driver, &looking, START, &refused, r#"[{"pulls": 0}]"#);
    assert_eq!(
        first_view(&result),
        "Open pull requests of trial: not known, as its host could not say: HTTP 403: API rate limit exceeded.\n\
         Branches of trial on its host with no item, 1, with or without a pull request:\n\
         - greet, at aaaaaaaaaaaa"
    );
    let local = HostRead {
        project: "trial".to_string(),
        pulls: Ok(None),
        branches: Ok(None),
    };
    let result = look_hosted(&driver, &looking, START, &local, r#"[{"pulls": 0}]"#);
    assert_eq!(
        first_view(&result),
        "The host of trial has no pull requests, as the local repository.\n\
         The host of trial keeps no branches apart from the local repository."
    );
    let result = look(&driver, &looking, START, "trial", r#"[{"pulls": 0}]"#);
    assert_eq!(
        first_view(&result),
        "Not given: the host of trial was not read for this request."
    );
    let result = look(&driver, &looking, START, "trial", r#"[{"main": 2}]"#);
    assert_eq!(
        first_view(&result),
        "Not given: `main` holds 2, which it does not take."
    );
}

// Under any bound that holds a line, following the view's notes gives every pull request and every branch no item has
// once, those on a pull request's branch never, whatever the titles' and names' bytes (oracle: the lists the host said).
// Fails where a piece passes the bound, or one is lost, given twice or given out of order.
#[test]
fn the_view_of_the_host_gives_each_once_under_any_bound() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let pulls = (1..=7)
        .map(|n| {
            open_pull(
                n * 3,
                &"试一试".repeat(usize::try_from(n).expect("small")),
                &format!("分支-{n}"),
                n % 2 == 0,
                START,
            )
        })
        .collect();
    let mut branches: Vec<HostBranch> = (1..=7).map(|n| host_branch(&format!("分支-{n}"), 'a', None)).collect();
    let free: Vec<String> = (0..11)
        .map(|n| format!("想法-{}-{n:02}", "长".repeat(n % 4 * 5)))
        .collect();
    branches.extend(free.iter().map(|name| host_branch(name, 'b', None)));
    branches.reverse();
    let host = HostRead {
        project: "trial".to_string(),
        pulls: Ok(Some(pulls)),
        branches: Ok(Some(branches)),
    };
    let mut names = free.clone();
    names.sort();
    let expected: Vec<String> = ((1..=7).map(|n| format!("PR{}", n * 3))).chain(names).collect();
    for bound in (700..2000).step_by(47) {
        let looking = looking(|bounds| bounds.pulls = bound);
        let mut input = r#"[{"pulls": 0}]"#.to_string();
        let mut given = Vec::new();
        for asked in 1.. {
            assert!(asked < 40, "bound {bound}: the pieces end");
            let result = look_hosted(&driver, &looking, START, &host, &input);
            let view = first_view(&result);
            assert!(view.len() <= bound, "bound {bound}: {} bytes: {view}", view.len());
            given.extend(
                (view.lines())
                    .filter(|line| line.starts_with("- PR") || line.starts_with("- 想法"))
                    .map(|line| line[2..].split([' ', ',']).next().expect("a name").to_string()),
            );
            match (view.lines().last()).and_then(asked_in) {
                Some(next) => input = next,
                None => break,
            }
        }
        assert_eq!(given, expected, "bound {bound}");
    }
}

// The view of the host past its bound gives the lines that fit and the view that gives the rest: asked in turn, the
// pieces give every pull request, the smallest number first, and every branch no item has, by name, once. A branch
// listed out of order by the host is given in its place. Fails where a piece passes the bound, no view is asked for,
// or a pull request or branch is lost or given twice.
#[test]
fn the_view_of_the_host_past_its_bound_goes_on_and_gives_each_pull_request_and_branch_once() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let pulls = (1..=40)
        .map(|n| open_pull(n, "Try it", &format!("try-{n}"), false, START))
        .collect();
    let branches = (0..100)
        .rev()
        .map(|n| host_branch(&format!("idea-{n:03}"), 'b', None))
        .collect();
    let host = HostRead {
        project: "trial".to_string(),
        pulls: Ok(Some(pulls)),
        branches: Ok(Some(branches)),
    };
    let looking = looking(|bounds| bounds.pulls = 1500);
    let mut input = r#"[{"pulls": 0}]"#.to_string();
    let mut given = Vec::new();
    for asked in 1.. {
        assert!(asked < 40, "the pieces end");
        let result = look_hosted(&driver, &looking, START, &host, &input);
        let view = first_view(&result);
        assert!(view.len() <= 1500, "{} bytes: {view}", view.len());
        given.extend(
            (view.lines())
                .filter(|line| line.starts_with("- PR") || line.starts_with("- idea-"))
                .map(|line| line[2..].split([' ', ',']).next().expect("a name").to_string()),
        );
        match (view.lines().last()).and_then(asked_in) {
            Some(next) => input = next,
            None => break,
        }
    }
    let expected: Vec<String> = ((1..=40).map(|n| format!("PR{n}")))
        .chain((0..100).map(|n| format!("idea-{n:03}")))
        .collect();
    assert_eq!(given, expected);
    let input = r#"[{"pulls": 0, "after": 1, "after_branch": "a"}]"#;
    let result = look_hosted(&driver, &looking, START, &host, input);
    assert!(
        result.ends_with("Not given: `pulls` takes no `after` with `after_branch`."),
        "{result}"
    );
}

/// A reading of a nightly workflow of the project `trial`, read at `read`, of the run of this number on the commit
/// named by forty times this letter, at `at`.
fn nightly(
    workflow: &str,
    state: store::NightlyState,
    (id, letter, at): (u64, char, u64),
    read: u64,
) -> store::NightlyRead {
    store::NightlyRead {
        project: "trial".to_string(),
        workflow: workflow.to_string(),
        read_at: work::Time(read),
        state,
        run: Some(store::NightlyRun {
            id,
            url: format!("https://github.com/o/r/actions/runs/{id}"),
            commit: letter.to_string().repeat(40),
            at: work::Time(at),
        }),
        why: None,
        held: false,
        found: None,
    }
}

// The view of main says what the engine knows of the project's main: its head not known where no work of it is told
// one, why the watch could not read it, red since the end of the nightly run that failed, no work waiting, and each
// nightly workflow the project declares with its latest run and result, the failed one with its failed jobs and tests,
// and one never read as not read yet. Fails where a workflow never read is left out, or main is said green or with no
// state.
#[test]
fn the_view_of_main_gives_its_head_its_red_and_each_nightly_workflows_latest_run() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let declared = ["bench.yml", "docs.yml", "nightly.yml"].map(str::to_string);
    driver.declare_nightly("trial", &declared);
    let mut failed = nightly(
        "nightly.yml",
        store::NightlyState::Failed,
        (7, 'b', START + 10 * S),
        START + 20 * S,
    );
    failed.found = Some(store::NightlyFound {
        jobs: vec![store::NightlyJob {
            name: "slow tests".to_string(),
            url: None,
            tail: None,
        }],
        jobs_unreadable: None,
        tests: store::NightlyTests::Read {
            failed: vec![store::NightlyTest {
                unit: "engine".to_string(),
                name: "a_long_test".to_string(),
            }],
            unbuilt: Vec::new(),
            more: 2,
        },
    });
    driver.keep_nightly(failed).unwrap();
    let passed = nightly(
        "bench.yml",
        store::NightlyState::Passed,
        (8, 'c', START + 5 * S),
        START + 20 * S,
    );
    driver.keep_nightly(passed).unwrap();
    driver.main_unreadable(work::Time(START + 30 * S), "trial", "git fetch failed");
    let looking = looking(|_| {});
    let result = look(&driver, &looking, START + 60 * S, "trial", r#"[{"main": 0}]"#);
    let lines: Vec<&str> = first_view(&result).lines().collect();
    assert_eq!(
        lines[..5],
        [
            "Main of trial: its head is not known, as no work of it that has not ended is told main's head.",
            "Its head could not be read since 2026-11-10T00:00:30Z (30s ago): git fetch failed.",
            "Red since 2026-11-10T00:00:10Z (50s ago).",
            "Works waiting for main: none.",
            "Nightly workflows:",
        ],
        "{lines:#?}"
    );
    assert_eq!(
        lines[5],
        "- bench.yml: passed, run https://github.com/o/r/actions/runs/8 on cccccccccccc at 2026-11-10T00:00:05Z (55s \
         ago)"
    );
    assert_eq!(lines[6], "- docs.yml: not read yet");
    // The line ends with the ID of the failure the engine confirms on main, the one an item names in `repairs_main`.
    let ids: Vec<String> = driver.main_failure_ids("trial").into_iter().collect();
    assert_eq!(ids.len(), 1, "{ids:#?}");
    assert_eq!(
        lines[7],
        format!(
            "- nightly.yml: failed, run https://github.com/o/r/actions/runs/7 on bbbbbbbbbbbb at 2026-11-10T00:00:10Z \
             (50s ago); main red by it since 2026-11-10T00:00:10Z (50s ago). Failure ID `{}`.",
            ids[0]
        )
    );
    assert_eq!(
        lines[8..],
        [
            "  Failed jobs: slow tests.",
            "  Failed tests: test a_long_test of engine, and 2 more."
        ]
    );
}

// The view of main says a nightly workflow the owner turned off on GitHub is turned off, and one whose first scheduled run
// is not due yet is not run yet, with the time it is due: each has a line of its own, in the order the project declares
// them, and neither is said as not known. Fails where either line is left out, or is said as the engine cannot say.
#[test]
fn the_view_of_main_says_a_workflow_turned_off_is_turned_off_and_one_not_yet_due_is_due_at_its_first_run() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let declared = ["nightly.yml", "whole-rebuild.yml"].map(str::to_string);
    driver.declare_nightly("trial", &declared);
    let mut due = nightly("nightly.yml", store::NightlyState::NotDue, (0, 'a', 0), START + 20 * S);
    due.run = None;
    due.why = Some("its first scheduled run is due at 2026-12-04 16:41 UTC".to_string());
    driver.keep_nightly(due).unwrap();
    let mut off = nightly(
        "whole-rebuild.yml",
        store::NightlyState::Off,
        (0, 'a', 0),
        START + 20 * S,
    );
    off.run = None;
    driver.keep_nightly(off).unwrap();
    let looking = looking(|_| {});
    let result = look(&driver, &looking, START + 60 * S, "trial", r#"[{"main": 0}]"#);
    let lines: Vec<&str> = first_view(&result).lines().collect();
    let first = lines
        .iter()
        .position(|line| *line == "Nightly workflows:")
        .unwrap_or_else(|| panic!("{lines:#?}"))
        + 1;
    assert_eq!(
        lines[first..],
        [
            "- nightly.yml: not run yet, its first scheduled run is due at 2026-12-04 16:41 UTC",
            "- whole-rebuild.yml: turned off on GitHub",
        ],
        "{lines:#?}"
    );
}

// The view of main past its bound gives the lines that fit and says how many it left out, within the bound; cut by
// the room the other views of the request left it, it says to ask it alone. Fails where the view passes its bound, or
// drops lines without saying so.
#[test]
fn the_view_of_main_past_its_bound_says_how_many_lines_it_left_out() {
    let (_dir, mut driver) = opened();
    home(&mut driver, "trial");
    let workflows: Vec<String> = (0..300).map(|n| format!("check-{n:03}.yml")).collect();
    driver.declare_nightly("trial", &workflows);
    let bounded = looking(|bounds| bounds.main = 3000);
    let result = look(&driver, &bounded, START, "trial", r#"[{"main": 0}]"#);
    let view = first_view(&result);
    assert!(view.len() <= 3000, "{} bytes", view.len());
    assert!(view.contains("\nNot known, as its head is not known.\n"), "{view}");
    let given = view.lines().filter(|line| line.starts_with("- check-")).count();
    assert!(given > 0, "{view}");
    assert!(
        view.ends_with(&format!(
            "({} more lines not given, past the 3000 bytes this view gives.)",
            300 - given
        )),
        "{view}"
    );
    // Cut by the room the request left it, below its own bound, it says to ask it alone.
    let crowded = looking(|bounds| bounds.total = 4000);
    let result = look(&driver, &crowded, START, "trial", r#"[{"main": 0}]"#);
    assert!(result.len() <= 4000, "{} bytes", result.len());
    assert!(result.ends_with(": ask it alone in a request.)"), "{result}");
}

/// The owner retitles the item at this time, saying why: a person's act of the item's record.
fn retitled(driver: &mut driver::Driver, at: u64, item: ItemNumber) {
    let title = store::ItemChange::Title("Write the greeting plainly".to_string());
    (driver.change(
        work::Time(at),
        Some("A plainer title."),
        &work::Actor::Owner,
        vec![(item, driver::Asked::Item(title))],
    ))
    .unwrap();
}

// An item's course is its record, its adding and what a person did to it and its work, and besides what the engine did
// of its own that an architect judges an item by: here the add and its request, the owner's retitling of it, then the
// engine's pause with why, in the order they happened. Fails where the course leaves out the engine's pause, so that a
// person's act stands with nothing after it to say why the work stopped, or gives them out of their order.
#[test]
fn an_items_course_holds_its_record_and_the_engines_own_pauses_in_order() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (item, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user, please."),
        &[trial],
        &[],
    );
    crate::routes::open_work(&mut driver, work::Time(START + S), work);
    retitled(&mut driver, START + S, item);
    let paused = engine::Event::Paused {
        by: decide::Pauser::Engine,
        why: Some("It spent more than it may.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    happened(&mut driver, START + 2 * S, work, paused);
    let input = format!(r#"[{{"item": {}, "part": "course", "from": 0}}]"#, item.0);
    let result = look(&driver, &looking(|_| {}), START + 100 * S, "trial", &input);
    let course = first_view(&result);
    let whats: Vec<&str> = (course.lines().skip(1))
        .map(|line| line.split_once(": ").map_or(line, |(_, rest)| rest))
        .collect();
    assert!(course.starts_with("Course, 4 entries:\n"), "{course}");
    let order = [
        "added, by ",
        "request written, by ",
        "titled \"Write the greeting plainly\", by ",
        "paused, by the engine",
    ];
    for (line, begins) in whats.iter().zip(order) {
        assert!(line.starts_with(begins), "{line:?} is not {begins:?}: {course}");
    }
    assert!(
        course.contains("paused, by the engine: It spent more than it may."),
        "{course}"
    );
}

// An item's course says that the item was linked to a failure of main, naming the failure, and that the link was taken
// off, in the order they were made. Reference: the words of the tool's file (`course_repairs_main` and
// `course_repairs_main_not` in flow/agents/tools/look.toml), read as the engine reads them. Fails where a link or its
// removal is left out of the course, the failure is not named, or the two come in the other order.
#[test]
fn an_items_course_names_the_failure_of_main_it_was_linked_to_and_says_the_link_was_taken_off() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (item, _work) = add(
        &mut driver,
        ("Mend the test", "trial", "Make it pass again."),
        &[trial],
        &[],
    );
    for (at, failure) in [(START + S, Some("f3a9")), (START + 2 * S, None)] {
        let change = store::ItemChange::RepairsMain(failure.map(str::to_string));
        (driver.change(
            work::Time(at),
            Some("It repairs main."),
            &work::Actor::Owner,
            vec![(item, driver::Asked::Item(change))],
        ))
        .unwrap();
    }
    let input = format!(r#"[{{"item": {}, "part": "course", "from": 0}}]"#, item.0);
    let result = look(&driver, &looking(|_| {}), START + 100 * S, "trial", &input);
    let course = first_view(&result);
    let linked = course
        .find("linked to the main failure `f3a9` for measurement priority")
        .unwrap_or_else(|| panic!("the link is not in the course: {course}"));
    let taken_off = course
        .find("no longer linked to a main failure")
        .unwrap_or_else(|| panic!("the removal is not in the course: {course}"));
    assert!(linked < taken_off, "{course}");
}

// The course gives a page of its lines, found back from the latest over the record and the engine's pauses together,
// and counts every line, saying how many come before the page and the view that gives the page before it: here the
// latest two of five, the owner's retitling and the engine's pause, then, before the time of the retitling, the three
// lines of the add, its tagging and its request, which share one time, so the page holds every line of that time past
// its bound and nothing comes before it. A time to read before is taken with the course alone. Fails where the course
// takes the latest of the record and of the engine's pauses apart, counts only what it gives, leaves lines out without
// saying how to get them, or leaves out or repeats a line at a page's edge.
#[test]
fn an_items_course_gives_a_page_of_its_lines_and_the_view_that_gives_the_page_before() {
    let (_dir, mut driver) = opened();
    let trial = home(&mut driver, "trial");
    let (item, work) = add(
        &mut driver,
        ("Write the greeting", "trial", "Greet the user, please."),
        &[trial],
        &[],
    );
    let tagged = store::ItemChange::Tagged("greeting".to_string());
    (driver.change(
        work::Time(START),
        Some("It greets."),
        &work::Actor::Owner,
        vec![(item, driver::Asked::Item(tagged))],
    ))
    .unwrap();
    crate::routes::open_work(&mut driver, work::Time(START + S), work);
    retitled(&mut driver, START + S, item);
    let paused = engine::Event::Paused {
        by: decide::Pauser::Engine,
        why: Some("It spent more than it may.".to_string()),
        waits_for: Vec::new(),
        batch: None,
    };
    happened(&mut driver, START + 2 * S, work, paused);
    let two = looking(|bounds| bounds.course = 2);
    let lines = |course: &str, skip: usize| -> Vec<String> {
        (course.lines().skip(skip))
            .map(|line| line.split_once(": ").map_or(line, |(_, rest)| rest).to_string())
            .collect()
    };
    let begins = |got: &[String], want: &[&str], course: &str| {
        assert_eq!(got.len(), want.len(), "{course}");
        for (line, start) in got.iter().zip(want) {
            assert!(line.starts_with(start), "{line:?} is not {start:?}: {course}");
        }
    };
    let input = format!(r#"[{{"item": {}, "part": "course", "from": 0}}]"#, item.0);
    let result = look(&driver, &two, START + 100 * S, "trial", &input);
    let latest = first_view(&result);
    let mut head = latest.lines();
    assert_eq!(head.next(), Some("Course, 5 entries:"), "{latest}");
    let note = head.next().expect("the note of what comes before the page");
    assert!(note.starts_with("(3 earlier not given: ask `"), "{latest}");
    begins(&lines(latest, 2), &["titled ", "paused, by the engine"], latest);
    // The note asks for the course before the time of the page's oldest line, the retitling.
    let asked = asked_in(note).expect("the note names a view");
    let view: Value = serde_json::from_str(&asked).expect("the view is a request");
    assert_eq!(view[0]["item"], item.0, "{asked}");
    assert_eq!(view[0]["part"], "course", "{asked}");
    assert_eq!(view[0]["before"], START + S, "{asked}");
    let result = look(&driver, &two, START + 100 * S, "trial", &asked);
    let earliest = first_view(&result);
    assert!(earliest.starts_with("Course, 5 entries:\n- "), "{earliest}");
    begins(
        &lines(earliest, 1),
        &["added, by ", "tagged greeting, by ", "request written, by "],
        earliest,
    );
    // A time to read before is taken with the course alone.
    for view in [
        format!(r#"[{{"item": {}, "before": 1}}]"#, item.0),
        format!(r#"[{{"item": {}, "part": "talk", "before": 1}}]"#, item.0),
    ] {
        let result = look(&driver, &two, START + 100 * S, "trial", &view);
        assert!(
            result.contains("`item` takes no `before` without the part `course`"),
            "{view}: {result}"
        );
    }
}

// A time still to come is said as one, not as one already past: the engine's wait before a round that failed in passing
// is tried again. Fails where the view says of it that it was no time ago.
#[test]
fn the_view_of_an_item_says_a_wait_still_to_come_as_a_time_to_come() {
    let (_dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let (item, work) = add(&mut driver, ("Write the greeting", "trial", "Say hello."), &[root], &[]);
    crate::routes::open_work(&mut driver, work::Time(START), work);
    let run = (driver.pending().into_iter())
        .find_map(|todo| match todo.effect {
            engine::Effect::Round { run, .. } if todo.work == work => Some(run),
            _ => None,
        })
        .expect("a round of the plan is given");
    let failed = engine::Event::Failed {
        run,
        why: "The answer was cut off.".to_string(),
        failure: decide::run::Failure::Passing,
        resets: None,
        hindrance: None,
        spent: engine::Spent::NOTHING,
        stopped_after_ms: None,
    };
    happened(&mut driver, START, work, failed);
    let request = format!(r#"[{{"item": {}}}]"#, item.0);
    let result = look(&driver, &looking(|_| {}), START, "trial", &request);
    let line = (result.lines())
        .find(|line| line.contains("the engine's wait until"))
        .unwrap_or_else(|| panic!("no wait is said: {result}"));
    assert!(line.contains("(in "), "{line}");
}

#[test]
fn an_architects_notice_view_reads_its_own_revision_and_withdrawal() {
    use store::Storage;
    let (dir, mut driver) = opened();
    let root = home(&mut driver, "trial");
    let other = home(&mut driver, "other");
    let (_, work) = add(&mut driver, ("Work of the project", "trial", "Check it."), &[root], &[]);
    let mut store = Store::open(dir.path().join("store.sqlite")).unwrap();
    let by = work::Actor::Architect {
        project: "trial".into(),
        work: root.0,
        run: decide::RunId(1),
        call: decide::HaltId(1),
    };
    let text = "Batch changes before requesting CI.  ";
    let active = store::ProjectNotice {
        revision: 1,
        text: Some(text.into()),
    };
    store
        .keep_project_notice(&by, "Conserve CI.", work::Time(START), &active)
        .unwrap();

    let views = looking(|_| {});
    let read = |work, project| {
        views.look(
            &driver,
            work::Time(START),
            (work, Some(project)),
            r#"[{"project_notice":true}]"#,
            None,
        )
    };
    let shown = read(WorkNumber(root.0), "trial");
    assert!(shown.contains("Project notice revision 1"), "{shown}");
    assert!(shown.contains(&format!("{text}\n")), "{shown}");
    let foreign = read(WorkNumber(other.0), "other");
    assert!(foreign.contains("There is no active project notice."), "{foreign}");
    let denied = read(work, "trial");
    assert!(denied.contains("Only the project's architect"), "{denied}");
    let selector = views.look(
        &driver,
        work::Time(START),
        (WorkNumber(other.0), Some("other")),
        r#"[{"project_notice":true,"project":"trial"}]"#,
        None,
    );
    assert!(selector.contains("`project_notice` takes no `project`"), "{selector}");
    assert!(!selector.contains(text), "{selector}");

    let withdrawn = store::ProjectNotice {
        revision: 2,
        text: None,
    };
    store
        .keep_project_notice(&by, "Capacity recovered.", work::Time(START), &withdrawn)
        .unwrap();
    let shown = read(WorkNumber(root.0), "trial");
    assert!(shown.contains("There is no active project notice."), "{shown}");
    assert!(!shown.contains(text), "{shown}");
}
