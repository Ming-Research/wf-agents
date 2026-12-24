use std::path::Path;

use driver::{FirstWrite, Launch, NewItem};
use engine::{Ask, Came, Effect, Event, Handed, Question, Spent, Way};
use flow::Has;
use store::{First, KeptFlow, Storage, Store, WorkNumber};
use work::{Acted, Work, talk::Who};

use super::*;

const NOW: Time = Time(1_794_268_800_000);
const PRIVATE_TALK: &str = "A private conversation message.";
const PRIVATE_REMARK: &str = "A private remark on a question.";
const PRIVATE_RESULT: &str = "A private result of a tool call.";

fn source(first: &str) -> (Driver, ItemNumber, WorkNumber) {
    source_in(Store::in_memory().expect("a store"), first)
}

fn open_source(store: Store, flows: Vec<flow::Compiled>) -> Driver {
    let (driver, _) = Driver::open(
        Box::new(store),
        flows,
        [("source".to_string(), 1)].into(),
        None,
        NOW,
        Launch::new("test", &["claude"]),
    )
    .expect("the driver opens");
    driver
}

fn source_in(store: Store, first: &str) -> (Driver, ItemNumber, WorkNumber) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/trial/flow");
    let mut source = flow::read(&path).expect("the flow reads");
    let plan = source.cells.get_mut("plan").expect("the plan's cell");
    *plan = plan
        .replace(
            "watches = [\"request\"]",
            "watches = [\"request\", \"plan_questions\", \"engineer_owner_messages\"]",
        )
        .replace(
            "outputs = [\"plan\"]",
            "tools = [\"run_tests\"]\noutputs = [\"plan\", \"plan_questions\"]",
        );
    plan.push_str("plan_questions = \"all\"\nengineer_owner_messages = { new_entries = 3 }\n");
    let mut questions: toml::Table = toml::from_str(include_str!("../../../../flow/data/of_a_cell/questions.toml"))
        .expect("the questions definition is TOML");
    for key in ["name", "what", "words"] {
        questions.remove(key);
    }
    source.files.insert(
        "blocks/plan_questions.toml".to_string(),
        toml::to_string(&questions).expect("the questions block is TOML"),
    );
    source.files.insert(
        "../data/of_a_line/owner_messages.toml".to_string(),
        include_str!("../../../../flow/data/of_a_line/owner_messages.toml").to_string(),
    );
    source_with_flow(store, first, compile_source(&source))
}

fn compile_source(source: &flow::Source) -> flow::Compiled {
    let has = Has {
        sources: [
            driver::DEPENDENCIES,
            driver::RUNNING,
            flow::ANSWER,
            flow::CONVERSATION,
            flow::WORDS,
        ]
        .map(str::to_string)
        .into(),
        acts: ["merge".to_string()].into(),
        tools: ["run_tests".to_string()].into(),
        ..Has::default()
    };
    flow::compile(source, &has).expect("the flow compiles")
}

fn source_with_flow(store: Store, first: &str, flow: flow::Compiled) -> (Driver, ItemNumber, WorkNumber) {
    let mut driver = open_source(store, vec![flow, repo_flows::home()]);
    let (root, _, _, _) = driver
        .add(
            NOW,
            NewItem {
                title: "Project root".to_string(),
                project: "source".to_string(),
                flow: repo_flows::HOME.to_string(),
                default_level: "1".to_string(),
                root: true,
                ..NewItem::default()
            },
            &Actor::Owner,
        )
        .expect("the root is added");
    let (item, work, _, _) = driver
        .add(
            NOW,
            NewItem {
                title: "Source".to_string(),
                project: "source".to_string(),
                flow: "trial".to_string(),
                default_level: "1".to_string(),
                under: vec![root],
                writes: vec![FirstWrite {
                    block: "request".into(),
                    content: first.to_string(),
                    value: None,
                }],
                ..NewItem::default()
            },
            &Actor::Owner,
        )
        .expect("the source is added");
    (driver, item, work)
}

fn keep_flow(store: &mut Store, flow: &flow::Compiled) -> String {
    let version = work::version_of(&flow.files);
    store
        .keep_flow(&KeptFlow {
            version: version.version.clone(),
            name: flow.name.clone(),
            files: flow
                .files
                .iter()
                .map(|(path, text)| (path.clone(), (version.files[path].clone(), text.clone())))
                .collect(),
            outline: flow::Outline::of(flow).to_json(),
        })
        .expect("the flow version is saved");
    version.version
}

fn open_stored_source(mut store: Store, flow: flow::Compiled, history: &Work) -> (Driver, ItemNumber, WorkNumber) {
    let first = First {
        title: "Historical source".to_string(),
        project: Some("source".to_string()),
        level: Some("1".to_string()),
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
    };
    let (item, work) = store
        .add(&first, &flow.name, NOW, history, Default::default())
        .expect("the source history is saved");
    let driver = open_source(store, vec![flow, repo_flows::home()]);
    (driver, item, work)
}

fn put_text(work: &mut Work, block: BlockId, content: &str, by: decide::Outsider) -> Seq {
    let at = work.tick();
    if work.moments.is_empty() {
        work.moments.push(work::Moment::of(at, NOW.into()));
    }
    work.records.push_written(decide::Written {
        at,
        block: block.clone(),
        by,
        matters: true,
        value: None,
        empty: false,
        said_to: None,
        exchange: None,
    });
    work.contents.insert((block, at), content.into());
    at
}

fn put_blocks(work: &mut Work, prefix: &str, count: usize) {
    for i in 0..count {
        put_text(
            work,
            BlockId(format!("{prefix}_{i:03}")),
            "A stored version.",
            decide::Outsider::Outside,
        );
    }
}

/// The trial flow where `plan_words` is an ordinary block the owner writes, and where it is a conversation with the
/// plan's cell and the build's.
fn plan_words_flows() -> (flow::Compiled, flow::Compiled) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/trial/flow");
    let mut source = flow::read(&path).expect("the flow reads");
    let plan = source.cells.get_mut("plan").expect("the plan's cell");
    *plan = plan.replace("watches = [\"request\"]", "watches = [\"request\", \"plan_words\"]");
    plan.push_str("plan_words = \"latest\"\n");
    let public_definition = "blocks/plan_words.toml";
    source
        .files
        .insert(public_definition.to_string(), "from = \"owner\"\n".to_string());
    let ordinary = compile_source(&source);

    // The next definition gives the same block to the legacy conversation and adds a conversation with the build.
    source
        .files
        .remove(public_definition)
        .expect("the ordinary definition is replaced");
    source.files.insert(
        "../data/of_a_cell/words.toml".to_string(),
        "name = \"{cell}_words\"\nfrom = \"words\"\nrecords_entries = true\ninterrupts = true\nshown = true\n\
         [writes]\nowner = \"The owner:\\n\\n{words}\"\nreply = \"An agent:\\n\\n{reply}\"\n"
            .to_string(),
    );
    let plan = source.cells.get_mut("plan").expect("the plan's cell");
    *plan = plan
        .replace("outputs = [\"plan\"]", "outputs = [\"plan\", \"plan_words\"]")
        .replace("plan_words = \"latest\"", "plan_words = \"all\"");
    let build = source.cells.get_mut("build").expect("the build's cell");
    *build = build
        .replace(
            "watches = [\"plan\", \"opinions\"]",
            "watches = [\"plan\", \"opinions\", \"build_words\"]",
        )
        .replace("outputs = [\"code\"]", "outputs = [\"code\", \"build_words\"]");
    build.push_str("build_words = \"all\"\n");
    let legacy = compile_source(&source);
    (ordinary, legacy)
}

#[test]
fn item_text_uses_the_retained_flow_at_each_write_to_exclude_legacy_conversations() {
    let (ordinary, legacy) = plan_words_flows();
    let mut store = Store::in_memory().expect("a store");
    let mut history = Work::default();
    history.added_on(keep_flow(&mut store, &ordinary));
    let public = "Notes on the public plan.";
    put_text(&mut history, "plan_words".into(), public, decide::Outsider::Person);
    history.onto(NOW.into(), Some(keep_flow(&mut store, &legacy)), Default::default());
    let private = "The owner:\n\nA private message.";
    for block in ["plan_words", "build_words"] {
        put_text(&mut history, block.into(), private, decide::Outsider::Outside);
    }
    let (driver, item, work) = open_stored_source(store, legacy, &history);
    let kept = driver.work(work).expect("the source is kept");
    let [first, second] = &kept.work.flows[..] else {
        panic!("the work was on both definitions");
    };
    assert!(first.version.is_some() && second.version.is_some());
    assert_ne!(first.version, second.version);
    let plan = BlockId::from("plan_words");
    let version_one = kept.work.records.place(&plan, 1).expect("the public version");
    let version_two = kept.work.records.place(&plan, 2).expect("the private version");
    assert!(version_one < second.at && second.at < version_two);
    assert_eq!(
        kept.work.contents[&(plan, version_two)]
            .read()
            .expect("the text is held")
            .as_ref(),
        private
    );

    let tool = &repo_flows::beside().tools[NAME];
    let ask = |request: Value| answer(&driver, tool, &request.to_string());
    let directory = ask(json!({"item": item.0}));
    assert!(directory.contains("`plan_words`, 1 versions"), "{directory}");
    assert!(!directory.contains("build_words"), "{directory}");
    let versions = ask(json!({"item": item.0, "block": "plan_words", "versions": true}));
    assert!(
        versions.lines().any(|line| line.starts_with("- Version 1,")),
        "{versions}"
    );
    assert!(!versions.contains("Version 2"), "{versions}");
    let latest = ask(json!({"item": item.0, "block": "plan_words"}));
    assert!(latest.lines().next().expect("a text heading").contains(", version 1,"));
    assert_eq!(bytes(&latest), public);
    assert_eq!(
        ask(json!({"item": item.0, "block": "plan_words", "version": 2})),
        "No readable text for version 2 of this block."
    );
    let refused = format!("{item} has no versions of that block.");
    for request in [
        json!({"item": item.0, "block": "build_words"}),
        json!({"item": item.0, "block": "build_words", "version": 1}),
        json!({"item": item.0, "block": "build_words", "versions": true}),
    ] {
        assert_eq!(ask(request), refused);
    }
}

#[test]
fn item_text_reads_only_versions_with_a_known_flow_after_a_reopen() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/trial/flow");
    let flow = compile_source(&flow::read(&path).expect("the flow reads"));
    let mut store = Store::in_memory().expect("a store");
    let mut history = Work::default();
    history.flows.push(work::OnFlow {
        at: Seq(0),
        version: None,
    });
    put_text(
        &mut history,
        "request".into(),
        "Unclassified earlier text.",
        decide::Outsider::Person,
    );
    put_blocks(&mut history, "old_block", 3 * ENTRIES);
    history.records.push_cancels(history.tick());
    history.records.push_releases(history.tick());

    // A reopened work gains the installed flow after its old writes.
    history.onto(
        Time(NOW.0 + 1000).into(),
        Some(keep_flow(&mut store, &flow)),
        Default::default(),
    );
    let reopened_at = history.tick();
    history.records.push_reopens(reopened_at);
    history
        .why_reopened
        .insert(reopened_at, "The item continues.".to_string());
    let at = put_text(
        &mut history,
        "request".into(),
        "A readable newer text.",
        decide::Outsider::Person,
    );
    history.moments.push(work::Moment::of(at, Time(NOW.0 + 1000).into()));
    history.acted.insert(at, Acted::by(Actor::Owner));
    put_blocks(&mut history, "public_block", ENTRIES + 1);
    let (driver, item, _) = open_stored_source(store, flow, &history);

    let tool = &repo_flows::beside().tools[NAME];
    let ask = |request: Value| answer(&driver, tool, &request.to_string());
    let new = ask(json!({"item": item.0, "block": "request"}));
    assert_eq!(bytes(&new), "A readable newer text.");
    assert_eq!(
        new.lines().next().expect("a text heading"),
        format!("`request` of {item}, version 2, 22 bytes, by the owner at 2026-11-10T00:00:01Z"),
        "the heading gives the original version number without counting the unclassified version"
    );
    let old = ask(json!({"item": item.0, "block": "request", "version": 1}));
    assert_eq!(old, "No readable text for version 1 of this block.");
    let versions = ask(json!({"item": item.0, "block": "request", "versions": true}));
    assert!(versions.contains("Version 2,"));
    assert!(!versions.contains("Version 1,"));
    let before = decide::entries_read();
    let directory = ask(json!({"item": item.0}));
    let inspected = decide::entries_read() - before;
    assert!(
        inspected <= 2 * ENTRIES as u64,
        "one directory page read {inspected} records"
    );
    assert!(directory.contains("`public_block_000`"));
    assert!(
        !directory.contains("old_block"),
        "neither the page nor its cursor names the old blocks"
    );
    let rest = ask(next(&directory));
    assert!(
        rest.contains(&format!("`public_block_{ENTRIES:03}`")) && rest.contains("`request`, 1 versions"),
        "{rest}"
    );
    assert!(!rest.contains("old_block"));
}

fn write(driver: &mut Driver, work: WorkNumber, content: &str) {
    driver
        .happened_by(
            Time(NOW.0 + 1000),
            work,
            Some(&Acted::by(Actor::Owner)),
            Event::Wrote {
                block: "request".into(),
                by: decide::Outsider::Person,
                content: content.to_string(),
                matters: true,
                value: None,
            },
        )
        .expect("a version is written");
}

fn keep_private_records(driver: &mut Driver, item: ItemNumber, work: WorkNumber) {
    driver
        .open_item(NOW, item, &Actor::Owner)
        .expect("the source is opened");
    let plan_run = |driver: &Driver| {
        driver
            .pending()
            .into_iter()
            .find_map(|todo| match todo.effect {
                Effect::Round { run, cell, .. } if todo.work == work && cell.as_str() == "plan" => Some(run),
                _ => None,
            })
            .expect("a plan round is running")
    };
    let call = Came::asks(vec![Ask::Tool {
        name: "run_tests".to_string(),
        input: r#"{"tests":["one_case"]}"#.to_string(),
    }]);
    let pending = driver
        .happened(
            NOW,
            work,
            Event::Returned {
                run: plan_run(driver),
                came: call,
                spent: Spent::NOTHING,
            },
        )
        .expect("the agent asks to run tests");
    let halt = pending
        .into_iter()
        .find_map(|todo| match todo.effect {
            Effect::Halt { halt, .. } if todo.work == work => Some(halt),
            _ => None,
        })
        .expect("the call is pending");
    driver
        .happened(
            NOW,
            work,
            Event::Done {
                halt,
                result: PRIVATE_RESULT.to_string(),
            },
        )
        .expect("the tool result is kept");
    let mut came = Came::hands_in(vec![Handed {
        block: "plan".into(),
        content: "A public plan.".to_string(),
        matters: true,
        value: None,
    }]);
    came.said.questions.push(Question::Asked {
        name: "scope".to_string(),
        waits: true,
        recommends: Some(1),
        ask: "How much should this work cover?".to_string(),
        options: ["Keep the scope.", "Extend the scope."]
            .map(|does| Way {
                does: does.to_string(),
                follows: "The plan follows the choice.".to_string(),
            })
            .into(),
        about: None,
        reasons: Default::default(),
    });
    driver
        .happened(
            NOW,
            work,
            Event::Returned {
                run: plan_run(driver),
                came,
                spent: Spent::NOTHING,
            },
        )
        .expect("the agent asks the owner a question");
    driver
        .happened(
            NOW,
            work,
            Event::Remarked {
                question: "scope".to_string(),
                version: 1,
                text: PRIVATE_REMARK.to_string(),
                reservation: None,
                awaits: None,
            },
        )
        .expect("the remark is kept");
    driver
        .happened(
            NOW,
            work,
            Event::Talked {
                who: Who::Owner,
                to: Who::Architect,
                after: 0,
                text: PRIVATE_TALK.to_string(),
            },
        )
        .expect("the conversation is kept");
    let kept = driver.work(work).expect("the source is kept").work;
    assert_eq!(
        kept.results
            .get(&halt)
            .expect("a stored result")
            .read()
            .expect("the text is held")
            .as_ref(),
        PRIVATE_RESULT
    );
    assert!(kept.remarks.iter().any(|remark| remark.text == PRIVATE_REMARK));
    assert!(kept.talked.iter().any(|message| message.text == PRIVATE_TALK));
}

fn next(result: &str) -> Value {
    let request = result
        .lines()
        .find_map(|line| line.strip_prefix("Continue with `")?.strip_suffix("`."))
        .expect("the result gives a continuation");
    serde_json::from_str(request).expect("a request")
}

fn bytes(result: &str) -> &str {
    let (_, rest) = result.split_once("\nText from byte ").expect("a payload");
    let (range, rest) = rest.split_once('\n').expect("the payload's header");
    let (_, length) = range
        .strip_suffix(" bytes:")
        .expect("byte label")
        .split_once(", ")
        .expect("a range");
    let (fence, rest) = rest.split_once('\n').expect("the opening fence");
    let (body, tail) = rest.split_at(length.parse().expect("a byte count"));
    assert_eq!(
        tail.lines().nth(1),
        Some(fence),
        "the closing fence follows the declared bytes"
    );
    body
}

#[test]
fn item_text_finds_older_versions_after_the_first_directory_page_and_reads_only_stored_blocks() {
    let (mut driver, item, work) = source("The referenced version.");
    keep_private_records(&mut driver, item, work);
    for number in 2..=33 {
        write(&mut driver, work, &format!("Newer text {number}."));
    }
    let tool = &repo_flows::beside().tools[NAME];
    let ask = |request: Value| answer(&driver, tool, &request.to_string());
    let directory = ask(json!({"item": item.0}));
    assert!(directory.contains("`request`, 33 versions"));
    let first = ask(json!({"item": item.0, "block": "request", "versions": true}));
    assert!(
        first
            .lines()
            .any(|line| line == "- Version 33, 14 bytes, by the owner at 2026-11-10T00:00:01Z")
    );
    assert!(!first.contains("Version 1,"));
    assert_eq!(next(&first)["before"], 2);
    let rest = ask(next(&first));
    assert!(
        rest.lines()
            .any(|line| line == "- Version 1, 23 bytes, by the owner at 2026-11-10T00:00:00Z"),
        "{rest}"
    );
    assert!(!rest.contains("Version 2,"));
    let original = ask(json!({"item": item.0, "block": "request", "version": 1}));
    assert_eq!(bytes(&original), "The referenced version.");
    let latest = ask(json!({"item": item.0, "block": "request"}));
    assert_eq!(bytes(&latest), "Newer text 33.");
    for private in [PRIVATE_TALK, PRIVATE_REMARK, PRIVATE_RESULT] {
        assert!(!directory.contains(private), "the block directory omits private text");
        assert!(
            !first.contains(private) && !rest.contains(private),
            "the version directory omits private text"
        );
    }
    for block in ["item_talk", "remarks", "results"] {
        assert!(
            !directory.contains(&format!("`{block}`")),
            "the block directory omits {block}"
        );
        for request in [
            json!({"item": item.0, "block": block}),
            json!({"item": item.0, "block": block, "version": 1}),
            json!({"item": item.0, "block": block, "versions": true}),
        ] {
            assert_eq!(ask(request), format!("{item} has no versions of that block."));
        }
    }
    assert!(ask(json!({"item": 999})).ends_with("is unavailable."));
    assert!(ask(json!({"item": item.0, "block": "request", "version": 34})).starts_with("No readable text"));
}

#[test]
fn item_text_keeps_the_explicit_version_when_a_new_write_arrives_between_pages() {
    let original = format!("{}   \n\n", "界".repeat(24_095));
    assert_eq!(original.len(), 72_290);
    let (mut driver, item, work) = source(&original);
    let tool = &repo_flows::beside().tools[NAME];
    let initial = answer(&driver, tool, &json!({"item": item.0, "block": "request"}).to_string());
    let request = next(&initial);
    assert_eq!(request["version"], 1);
    assert_eq!(request["from"], bytes(&initial).len());
    write(&mut driver, work, "The latest version.");
    let rest = answer(&driver, tool, &request.to_string());
    assert_eq!(format!("{}{}", bytes(&initial), bytes(&rest)), original);
    assert!(initial.len() <= 49_152 && rest.len() <= 49_152);
    let ask_at = |from| {
        answer(
            &driver,
            tool,
            &json!({"item": item.0, "block": "request", "version": 1, "from": from}).to_string(),
        )
    };
    assert_eq!(bytes(&ask_at(original.len())), "");
    for from in [1, original.len() + 1] {
        assert_eq!(ask_at(from), tool.texts["invalid_offset"]);
    }
    let negative = json!({"item": item.0, "block": "request", "version": 1, "from": -1});
    assert_eq!(
        answer(&driver, tool, &negative.to_string()),
        tool.texts["invalid_offset"]
    );
}

fn ordinary_flow() -> flow::Compiled {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/trial/flow");
    compile_source(&flow::read(&path).expect("the flow reads"))
}

/// A source whose history is given whole: each block's text is a write of the owner's, one after another.
fn stored_texts(texts: &[(String, String)]) -> (Driver, ItemNumber) {
    let flow = ordinary_flow();
    let mut store = Store::in_memory().expect("a store");
    let mut history = Work::default();
    history.added_on(keep_flow(&mut store, &flow));
    for (block, text) in texts {
        put_text(&mut history, block.as_str().into(), text, decide::Outsider::Person);
    }
    let (driver, item, _) = open_stored_source(store, flow, &history);
    (driver, item)
}

/// A source with `plan_words` written in turn, each step on the legacy conversation flow or on the ordinary one.
fn plan_words_history(steps: &[(bool, &str)]) -> (Driver, ItemNumber) {
    let (ordinary, legacy) = plan_words_flows();
    let mut store = Store::in_memory().expect("a store");
    let versions = [keep_flow(&mut store, &ordinary), keep_flow(&mut store, &legacy)];
    let mut history = Work::default();
    let mut on = None;
    for (is_legacy, text) in steps {
        if on != Some(*is_legacy) {
            let version = versions[usize::from(*is_legacy)].clone();
            match on {
                None => history.added_on(version),
                Some(_) => history.onto(NOW.into(), Some(version), Default::default()),
            }
            on = Some(*is_legacy);
        }
        let by = if *is_legacy {
            decide::Outsider::Outside
        } else {
            decide::Outsider::Person
        };
        put_text(&mut history, "plan_words".into(), text, by);
    }
    let current = if on == Some(true) { legacy } else { ordinary };
    let (driver, item, _) = open_stored_source(store, current, &history);
    (driver, item)
}

#[test]
fn item_text_hides_conversation_versions_whichever_flow_the_work_moved_to_or_from() {
    let tool = &repo_flows::beside().tools[NAME];
    let private = "The owner:\n\nA private message.";
    // Moving from a conversation to an ordinary block, and back to an ordinary block after a conversation.
    for (steps, readable) in [
        (vec![(true, private), (false, "Public.")], vec![2]),
        (vec![(false, "First."), (true, private), (false, "Third.")], vec![1, 3]),
    ] {
        let (driver, item) = plan_words_history(&steps);
        let ask = |request: Value| answer(&driver, tool, &request.to_string());
        let directory = ask(json!({"item": item.0}));
        assert!(
            directory.contains(&format!("`plan_words`, {} versions", readable.len())),
            "{directory}"
        );
        let list = ask(json!({"item": item.0, "block": "plan_words", "versions": true}));
        for number in 1..=steps.len() {
            let listed = list
                .lines()
                .any(|line| line.starts_with(&format!("- Version {number},")));
            assert_eq!(listed, readable.contains(&number), "version {number} in {list}");
            let read = ask(json!({"item": item.0, "block": "plan_words", "version": number}));
            assert_eq!(
                !read.starts_with("No readable text"),
                readable.contains(&number),
                "version {number}: {read}"
            );
            if !readable.contains(&number) {
                assert!(!read.contains("A private message"), "{read}");
            }
        }
        let latest = ask(json!({"item": item.0, "block": "plan_words"}));
        let last = *readable.last().expect("a readable version");
        assert!(
            latest.starts_with(&format!("`plan_words` of {item}, version {last},")),
            "{latest}"
        );
        assert_eq!(bytes(&latest), steps[last - 1].1);
    }
}

#[test]
fn item_text_names_the_writer_of_each_version_as_the_tool_words_say() {
    let flow = ordinary_flow();
    let mut store = Store::in_memory().expect("a store");
    let mut history = Work::default();
    history.added_on(keep_flow(&mut store, &flow));
    let line = Actor::Line {
        line: "engineer".to_string(),
        work: 1,
        run: RunId(3),
        call: None,
    };
    let architect = Actor::Architect {
        project: "source".to_string(),
        work: 1,
        run: RunId(2),
        call: decide::HaltId(1),
    };
    let writers = [
        ("by_owner", decide::Outsider::Person, Some(Actor::Owner), "the owner"),
        (
            "by_session",
            decide::Outsider::Person,
            Some(Actor::Session("reviewer".to_string())),
            "session reviewer",
        ),
        (
            "by_architect",
            decide::Outsider::Person,
            Some(architect),
            "the architect of source",
        ),
        ("by_line", decide::Outsider::Person, Some(line), "engineer"),
        ("by_engine", decide::Outsider::Outside, None, "the engine"),
        ("by_nobody_known", decide::Outsider::Person, None, "unknown"),
    ];
    for (i, (block, who, actor, _)) in writers.iter().enumerate() {
        let at = put_text(&mut history, (*block).into(), "text", *who);
        // Who acted is kept with the moment a write began, so each write has its own.
        if i > 0 {
            history.moments.push(work::Moment::of(at, NOW.into()));
        }
        if let Some(actor) = actor {
            history.acted.insert(at, Acted::by(actor.clone()));
        }
    }
    let (driver, item, _) = open_stored_source(store, flow, &history);
    let tool = &repo_flows::beside().tools[NAME];
    let ask = |request: Value| answer(&driver, tool, &request.to_string());
    for (block, _, _, name) in writers {
        let read = ask(json!({"item": item.0, "block": block}));
        let heading = read.lines().next().expect("a heading");
        let expected = format!("`{block}` of {item}, version 1, 4 bytes, by {name} at ");
        assert!(heading.starts_with(&expected), "{heading}");
        let list = ask(json!({"item": item.0, "block": block, "versions": true}));
        assert!(
            list.lines()
                .any(|line| line.starts_with(&format!("- Version 1, 4 bytes, by {name} at "))),
            "{list}"
        );
    }
}

#[test]
fn item_text_names_the_cell_and_run_that_wrote_a_version() {
    let (mut driver, item, work) = source("The request.");
    keep_private_records(&mut driver, item, work);
    let tool = &repo_flows::beside().tools[NAME];
    let ask = |request: Value| answer(&driver, tool, &request.to_string());
    let directory = ask(json!({"item": item.0}));
    assert!(directory.contains("`plan`, 1 versions"), "{directory}");
    let read = ask(json!({"item": item.0, "block": "plan"}));
    let heading = read.lines().next().expect("a heading");
    assert!(
        heading.starts_with(&format!("`plan` of {item}, version 1, 14 bytes, by plan run ")),
        "{heading}"
    );
    assert_eq!(bytes(&read), "A public plan.");
}

#[test]
fn item_text_answers_out_of_range_requests_in_its_own_words() {
    let (driver, item, _) = source("A stored text.");
    let tool = &repo_flows::beside().tools[NAME];
    let ask = |request: Value| answer(&driver, tool, &request.to_string());
    let missing = |version: u64| format!("No readable text for version {version} of this block.");
    for version in [0, 2, u64::MAX] {
        assert_eq!(
            ask(json!({"item": item.0, "block": "request", "version": version})),
            missing(version)
        );
    }
    assert_eq!(
        ask(json!({"item": 0})),
        format!("Item {} is unavailable.", ItemNumber(0))
    );
    assert_eq!(
        bytes(&ask(
            json!({"item": item.0, "block": "request", "version": 1, "from": 14})
        )),
        ""
    );
    for from in [json!(15), json!(u64::MAX), json!(-1), json!(1.5), json!(1e3)] {
        let request = json!({"item": item.0, "block": "request", "version": 1, "from": from});
        assert_eq!(ask(request), tool.texts["invalid_offset"], "from {from}");
    }
    let item = item.0;
    for request in [
        json!({"item": item, "block": "request", "from": 0}),
        json!({"item": item, "from": 0, "version": 1}),
        json!({"item": item, "block": "request", "versions": true, "version": 1}),
        json!({"item": item, "block": "request", "versions": true, "from": 0}),
        json!({"item": item, "block": "request", "versions": true, "before": 0}),
        json!({"item": item, "block": "request", "before": 2}),
        json!({"item": item, "block": "request", "after": "request"}),
        json!({"item": item, "block": ""}),
        json!({"item": item, "versions": true}),
        json!({"item": item, "unknown": 1}),
        json!({"item": -1}),
        json!({"item": "one"}),
        json!({}),
    ] {
        assert_eq!(ask(request.clone()), tool.texts["invalid"], "{request}");
    }
    let oldest = ask(json!({"item": item, "block": "request", "versions": true, "before": 1}));
    assert!(oldest.ends_with("\nNo more entries."), "{oldest}");
    let beyond = ask(json!({"item": item, "block": "request", "versions": true, "before": u64::MAX}));
    assert!(beyond.lines().any(|line| line.starts_with("- Version 1,")), "{beyond}");
}

#[test]
fn item_text_gives_an_empty_version_as_an_empty_fenced_text() {
    let (driver, item) = stored_texts(&[("note".to_string(), String::new())]);
    let tool = &repo_flows::beside().tools[NAME];
    let read = answer(&driver, tool, &json!({"item": item.0, "block": "note"}).to_string());
    assert!(
        read.lines()
            .next()
            .expect("a heading")
            .contains(", version 1, 0 bytes, by "),
        "{read}"
    );
    assert_eq!(bytes(&read), "");
    assert!(!read.contains("Continue with"), "{read}");
}

/// The names a directory page lists, and what it continues with.
fn listed(reply: &str) -> (Vec<String>, Option<Value>) {
    let names = reply
        .lines()
        .filter_map(|line| Some(line.strip_prefix("- `")?.split_once('`')?.0.to_string()))
        .collect();
    let more = reply
        .lines()
        .last()
        .and_then(|line| line.strip_prefix("Continue with `")?.strip_suffix("`."))
        .map(|request| serde_json::from_str(request).expect("a request"));
    (names, more)
}

#[test]
fn item_text_directory_pages_list_every_block_once_at_each_page_size() {
    let tool = &repo_flows::beside().tools[NAME];
    let blocks = |count: usize, width: usize| -> Vec<String> { (0..count).map(|i| format!("{i:0>width$}")).collect() };
    // Around the entry bound (the directory also lists two blocks of the engine), where the page count is exact, and with names long enough that the byte bound cuts a
    // page before the entry bound does.
    for (names, most_per_page, exact_pages) in [
        (blocks(ENTRIES - 2, 6), ENTRIES, Some(1)),
        (blocks(ENTRIES - 1, 6), ENTRIES, Some(2)),
        (blocks(2 * ENTRIES - 1, 6), ENTRIES, Some(3)),
        (blocks(60, 2000), 24, None),
    ] {
        let texts: Vec<_> = names.iter().map(|name| (name.clone(), "x".to_string())).collect();
        let (driver, item) = stored_texts(&texts);
        let mut request = json!({"item": item.0});
        let mut found = Vec::new();
        let mut pages = 0;
        loop {
            let reply = answer(&driver, tool, &request.to_string());
            assert!(reply.len() <= BYTES, "a page of {} bytes", reply.len());
            let (names_on_page, more) = listed(&reply);
            assert!(!names_on_page.is_empty(), "every page lists a block: {reply}");
            assert!(
                names_on_page.len() <= most_per_page,
                "{} blocks on a page",
                names_on_page.len()
            );
            found.extend(names_on_page);
            pages += 1;
            match more {
                Some(next) => request = next,
                None => break,
            }
            assert!(pages < 100, "the directory ends");
        }
        // The engine's own blocks `dependencies` and `running` follow the digits in the directory.
        let engine = ["dependencies", "running"].map(String::from);
        assert_eq!(found, [names.clone(), engine.to_vec()].concat());
        match exact_pages {
            Some(exact) => assert_eq!(pages, exact, "{} blocks", names.len()),
            None => assert!(
                pages > found.len().div_ceil(ENTRIES),
                "the byte bound cut pages: {pages}"
            ),
        }
    }
}

#[test]
fn item_text_version_pages_do_not_move_when_newer_versions_arrive() {
    let (mut driver, item, work) = source("Version one.");
    for number in 2..=40 {
        write(&mut driver, work, &format!("Text {number}."));
    }
    let tool = &repo_flows::beside().tools[NAME];
    let versions = json!({"item": item.0, "block": "request", "versions": true});
    let first = answer(&driver, tool, &versions.to_string());
    let more = next(&first);
    assert_eq!(more["before"], 9);
    let rest = answer(&driver, tool, &more.to_string());
    for number in 1..=8 {
        assert!(
            rest.lines()
                .any(|line| line.starts_with(&format!("- Version {number},"))),
            "{rest}"
        );
    }
    for number in 41..=45 {
        write(&mut driver, work, &format!("Text {number}."));
    }
    assert_eq!(answer(&driver, tool, &more.to_string()), rest);
    let fresh = answer(&driver, tool, &versions.to_string());
    assert!(fresh.lines().any(|line| line.starts_with("- Version 45,")), "{fresh}");
    assert_eq!(next(&fresh)["before"], 14);
}

/// One reply of a text, split at its declared bytes.
struct Page<'a> {
    head: &'a str,
    from: usize,
    fence: &'a str,
    body: &'a str,
    after: &'a str,
}

fn page(reply: &str) -> Page<'_> {
    let (head, rest) = reply.split_once("\nText from byte ").expect("a payload");
    let (range, rest) = rest.split_once('\n').expect("the payload's header");
    let (from, length) = range
        .strip_suffix(" bytes:")
        .expect("a byte label")
        .split_once(", ")
        .expect("a range");
    let (fence, rest) = rest.split_once('\n').expect("the opening fence");
    let (body, tail) = rest.split_at(length.parse().expect("a byte count"));
    let after = tail
        .strip_prefix('\n')
        .and_then(|tail| tail.strip_prefix(fence))
        .expect("the closing fence follows the declared bytes");
    Page {
        head,
        from: from.parse().expect("a byte offset"),
        fence,
        body,
        after,
    }
}

#[test]
fn item_text_pages_cut_at_the_byte_bound_return_the_exact_text() {
    let tool = &repo_flows::beside().tools[NAME];
    let backticks = "`".repeat(60_000);
    let mut runs = String::new();
    for i in 0..500 {
        runs.push_str(&"`".repeat(i % 500));
        runs.push('界');
        runs.push('\n');
    }
    runs.push_str("   \n\n");
    let wide = format!("{}x ", "界".repeat(20_000));
    for body in [backticks, runs, wide] {
        let (driver, item, _) = source(&body);
        let mut request = json!({"item": item.0, "block": "request"});
        let mut whole = String::new();
        let mut head: Option<String> = None;
        for turn in 0.. {
            assert!(turn < 60, "the text ends");
            let reply = answer(&driver, tool, &request.to_string());
            assert!(reply.len() <= BYTES, "a reply of {} bytes", reply.len());
            let page = page(&reply);
            assert_eq!(page.from, whole.len());
            assert!(!page.body.is_empty(), "a page makes progress");
            let longest = page.body.split(|c| c != '`').map(str::len).max().unwrap_or(0);
            assert!(
                page.fence.len() >= 3 && page.fence.bytes().all(|byte| byte == b'`') && page.fence.len() > longest,
                "a fence of {} around a run of {longest}",
                page.fence.len()
            );
            assert_eq!(
                head.get_or_insert_with(|| page.head.to_string()).as_str(),
                page.head,
                "the heading is the same on every page"
            );
            whole.push_str(page.body);
            if page.after.is_empty() {
                break;
            }
            let more = page
                .after
                .strip_prefix("\nContinue with `")
                .and_then(|after| after.strip_suffix("`."))
                .expect("a continuation ends the reply");
            request = serde_json::from_str(more).expect("a request");
            assert_eq!(request["from"], whole.len());
            assert_eq!(request["version"], 1);
        }
        assert_eq!(whole, body);
    }
}

/// A store's source of texts that has lost every version of the request.
struct LostRequest(std::sync::Arc<dyn work::TextSource>);

impl work::TextSource for LostRequest {
    fn read(&self, key: &work::TextKey) -> Result<std::sync::Arc<str>, String> {
        match key {
            work::TextKey::Version { block, .. } if block.0 == "request" => Err("the test lost it".to_string()),
            _ => self.0.read(key),
        }
    }
}

// A version that cannot be read is answered as one that cannot be, naming it and why, while the item's blocks are
// listed and its other texts given. Fails where the version is given as empty, or the block as holding none.
#[test]
fn item_text_says_of_a_version_it_cannot_read_that_it_cannot() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/trial/flow");
    let flow = compile_source(&flow::read(&path).expect("the flow reads"));
    let mut store = Store::in_memory().expect("a store");
    store.read_texts_through(|inner| std::sync::Arc::new(LostRequest(inner)));
    let mut history = Work::default();
    history.added_on(keep_flow(&mut store, &flow));
    let asked = "The words asked for.";
    put_text(&mut history, "request".into(), asked, decide::Outsider::Person);
    put_text(&mut history, "plan".into(), "The plan.", decide::Outsider::Outside);
    let (driver, item, _) = open_stored_source(store, flow, &history);
    let tool = &repo_flows::beside().tools[NAME];
    let ask = |request: Value| answer(&driver, tool, &request.to_string());
    let directory = ask(json!({"item": item.0}));
    assert!(
        directory.contains("`request`") && directory.contains("`plan`"),
        "{directory}"
    );
    let lost = ask(json!({"item": item.0, "block": "request"}));
    assert!(
        lost.contains("cannot be read: the test lost it") && !lost.contains(asked),
        "{lost}"
    );
    assert_eq!(bytes(&ask(json!({"item": item.0, "block": "plan"}))), "The plan.");
}
